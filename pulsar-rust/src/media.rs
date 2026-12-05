use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use laravel::auth::{Auth, Authenticatable};
use laravel::container::Inject;
use laravel::http::{HeaderValue, UploadedFile, header};
use laravel::model::Model;
use laravel::prelude::*;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::validation::InvalidInput;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::field::{Field, View};
use crate::resource::{BoxFuture, Registry};

#[cfg(feature = "spatie-medialibrary")]
mod library;

#[cfg(feature = "spatie-medialibrary")]
pub use library::{file, image, images, listen, private_disk, register};

const DEFAULT_MAX_SIZE: u64 = 10 * 1024 * 1024;

const DEFAULT_MAX_FILES: usize = 10;

const STAGING_ROOT: &str = "panel-uploads";

const STAGING_LIFETIME: Duration = Duration::from_secs(24 * 60 * 60);

pub(crate) const THUMB: &str = "thumb";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaItem {
    pub id: i64,
    pub name: String,
    pub size: u64,
    pub mime_type: String,
    pub thumbnail: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedUpload {
    pub token: String,
    pub name: String,
    pub mime_type: String,
    pub disk: String,
    pub key: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaSlot {
    Kept(i64),
    Added(StagedUpload),
}

type LoadHook<M, U> =
    Arc<dyn Fn(U, M) -> BoxFuture<'static, laravel::Result<Vec<MediaItem>>> + Send + Sync>;

type SyncHook<M, U> =
    Arc<dyn Fn(U, M, Vec<MediaSlot>) -> BoxFuture<'static, laravel::Result<()>> + Send + Sync>;

type OpenHook<M, U> =
    Arc<dyn Fn(U, M, i64, String) -> BoxFuture<'static, laravel::Result<Response>> + Send + Sync>;

pub struct MediaHooks<M, U> {
    load: LoadHook<M, U>,
    sync: SyncHook<M, U>,
    open: OpenHook<M, U>,
}

impl<M, U> Clone for MediaHooks<M, U> {
    fn clone(&self) -> Self {
        Self {
            load: self.load.clone(),
            sync: self.sync.clone(),
            open: self.open.clone(),
        }
    }
}

impl<M, U> MediaHooks<M, U> {
    pub fn new<Load, Loaded, Save, Saved, Open, Opened>(load: Load, sync: Save, open: Open) -> Self
    where
        Load: Fn(U, M) -> Loaded + Send + Sync + 'static,
        Loaded: Future<Output = laravel::Result<Vec<MediaItem>>> + Send + 'static,
        Save: Fn(U, M, Vec<MediaSlot>) -> Saved + Send + Sync + 'static,
        Saved: Future<Output = laravel::Result<()>> + Send + 'static,
        Open: Fn(U, M, i64, String) -> Opened + Send + Sync + 'static,
        Opened: Future<Output = laravel::Result<Response>> + Send + 'static,
    {
        Self {
            load: Arc::new(move |user, record| Box::pin(load(user, record))),
            sync: Arc::new(move |user, record, slots| Box::pin(sync(user, record, slots))),
            open: Arc::new(move |user, record, id, conversion| {
                Box::pin(open(user, record, id, conversion))
            }),
        }
    }
}

pub(crate) struct MediaParts<M, U> {
    hooks: MediaHooks<M, U>,
    accept: Vec<String>,
    max_size: u64,
    max_files: usize,
}

impl<M: Model, U> Field<M, U> {
    pub fn image(label: &'static str, name: &'static str, hooks: MediaHooks<M, U>) -> Self {
        Self::media(label, "image", name, parts(hooks, 1), false)
    }

    pub fn images(label: &'static str, name: &'static str, hooks: MediaHooks<M, U>) -> Self {
        Self::media(label, "images", name, parts(hooks, DEFAULT_MAX_FILES), true)
    }

    pub fn file(label: &'static str, name: &'static str, hooks: MediaHooks<M, U>) -> Self {
        Self::media(label, "file", name, parts(hooks, 1), true)
    }

    pub fn accept<const N: usize>(mut self, mime_types: [&str; N]) -> Self {
        if let Some(media) = self.media_parts_mut() {
            media.accept = mime_types
                .iter()
                .map(|mime_type| (*mime_type).to_owned())
                .collect();
        }

        self
    }

    pub fn max_size(mut self, bytes: u64) -> Self {
        if let Some(media) = self.media_parts_mut() {
            media.max_size = bytes;
        }

        self
    }

    pub fn max_files(mut self, count: usize) -> Self {
        if let Some(media) = self.media_parts_mut() {
            media.max_files = count;
        }

        self
    }
}

fn parts<M, U>(hooks: MediaHooks<M, U>, max_files: usize) -> MediaParts<M, U> {
    MediaParts {
        hooks,
        accept: Vec::new(),
        max_size: DEFAULT_MAX_SIZE,
        max_files,
    }
}

pub(crate) fn describe<M: Model, U>(
    field: &Field<M, U>,
    descriptor: &mut serde_json::Map<String, Value>,
) {
    let Some(media) = field.media_parts() else {
        return;
    };
    descriptor.insert("accept".into(), json!(media.accept));
    descriptor.insert("max_size".into(), json!(media.max_size));
    if field.component() == "images" {
        descriptor.insert("max_files".into(), json!(media.max_files));
    }
}

fn invalid_message<M: Model, U>(field: &Field<M, U>) -> String {
    field.selected_message()
}

pub(crate) fn checked_references<M: Model, U>(
    field: &Field<M, U>,
    value: &Value,
) -> Result<Vec<Value>, String> {
    let Some(media) = field.media_parts() else {
        return Err(invalid_message(field));
    };
    let posted = match value {
        Value::Null => return Ok(Vec::new()),
        Value::Array(items) => items,
        _ => return Err(invalid_message(field)),
    };
    if posted.len() > media.max_files {
        return Err(field.message(
            "max_files",
            "The :attribute field must not have more than :max items.",
            &[(":max", media.max_files.to_string())],
        ));
    }
    let mut references: Vec<Value> = Vec::with_capacity(posted.len());
    for item in posted {
        let Some(reference) = reference_of(item) else {
            return Err(invalid_message(field));
        };
        if references.contains(&reference) {
            return Err(invalid_message(field));
        }
        references.push(reference);
    }

    Ok(references)
}

fn reference_of(item: &Value) -> Option<Value> {
    let object = item.as_object()?;
    if object.len() != 1 {
        return None;
    }
    if let Some(token) = object.get("upload").and_then(Value::as_str) {
        return valid_token(token).then(|| json!({ "upload": token }));
    }
    let id = object.get("id").and_then(Value::as_i64)?;

    (id >= 1).then(|| json!({ "id": id }))
}

fn valid_token(token: &str) -> bool {
    token.len() == 64 && token.chars().all(|character| character.is_ascii_hexdigit())
}

fn staging_directory(user: &str, resource: &str, attribute: &str, token: &str) -> String {
    format!("{STAGING_ROOT}/{user}/{resource}/{attribute}/{token}")
}

pub(crate) fn owner_of<U: Authenticatable>(user: &U) -> String {
    match serde_json::to_value(user.auth_id()) {
        Ok(Value::String(text)) => text,
        Ok(other) => other.to_string(),
        Err(_) => String::new(),
    }
}

fn safe_file_name(name: &str) -> String {
    let base = name
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    let cleaned: String = base
        .chars()
        .map(|character| {
            if "\\:\0".contains(character) || character < ' ' {
                return '-';
            }

            character
        })
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return "file".to_owned();
    }

    cleaned
}

fn new_token() -> String {
    let digest = Sha256::digest(laravel::str::random(64).as_bytes());

    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn sniffed(content: &[u8]) -> String {
    infer::get(content)
        .map(|kind| kind.mime_type())
        .unwrap_or("application/octet-stream")
        .to_owned()
}

fn extension_of(mime_type: &str) -> &str {
    match mime_type {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/avif" => "avif",
        "image/svg+xml" => "svg",
        "application/pdf" => "pdf",
        "application/zip" => "zip",
        "text/plain" => "txt",
        "text/csv" => "csv",
        other => other,
    }
}

pub struct UploadRules {
    pub(crate) accept: Vec<String>,
    pub(crate) max_size: u64,
}

pub(crate) fn upload_rules<M: Model, U>(
    fields: &[Field<M, U>],
    attribute: &str,
) -> Option<UploadRules> {
    let field = fields
        .iter()
        .find(|field| field.attribute == attribute && field.is_editable())?;
    let media = field.media_parts()?;

    Some(UploadRules {
        accept: media.accept.clone(),
        max_size: media.max_size,
    })
}

fn upload_problem(rules: &UploadRules, file: Option<&UploadedFile>) -> Option<String> {
    let Some(file) = file else {
        return Some("The file field is required.".to_owned());
    };
    let detected = file.content_type().unwrap_or("application/octet-stream");
    if !rules.accept.is_empty() && !rules.accept.iter().any(|accepted| accepted == detected) {
        let extensions: Vec<&str> = rules
            .accept
            .iter()
            .map(|accepted| extension_of(accepted))
            .collect();

        return Some(format!(
            "The file field must be a file of type: {}.",
            extensions.join(", ")
        ));
    }
    if file.size() > rules.max_size {
        return Some(format!(
            "The file field must not be greater than {} kilobytes.",
            rules.max_size / 1024
        ));
    }

    None
}

fn upload_failure(message: String) -> Response {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(json!({ "errors": { "file": message } })),
    )
        .into_response()
}

#[derive(Deserialize)]
pub(crate) struct UploadParams {
    key: String,
    field: String,
}

#[laravel::input]
#[validate(anyone)]
pub(crate) struct UploadForm {
    file: Option<UploadedFile>,
}

#[derive(Deserialize)]
pub(crate) struct ActionUploadParams {
    key: String,
    action: String,
    field: String,
}

pub(crate) async fn action_upload<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<ActionUploadParams>,
    Valid(form): Valid<UploadForm>,
) -> laravel::Result<Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let Some(rules) = resource
        .action_upload_rules(&user, &params.action, &params.field)
        .await?
    else {
        laravel::abort!(403);
    };

    stage(&user, &params.key, &params.field, &rules, form).await
}

pub(crate) async fn upload<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<UploadParams>,
    Valid(form): Valid<UploadForm>,
) -> laravel::Result<Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let Some(rules) = resource.upload_rules(&user, &params.field).await? else {
        laravel::abort!(403);
    };

    stage(&user, &params.key, &params.field, &rules, form).await
}

async fn stage<U: Authenticatable>(
    user: &U,
    resource: &str,
    attribute: &str,
    rules: &UploadRules,
    form: UploadForm,
) -> laravel::Result<Response> {
    if let Some(problem) = upload_problem(rules, form.file.as_ref()) {
        return Ok(upload_failure(problem));
    }
    let Some(file) = form.file else {
        return Ok(upload_failure("The file field is required.".to_owned()));
    };

    let token = new_token();
    let name = safe_file_name(file.client_name());
    let directory = staging_directory(&owner_of(user), resource, attribute, &token);
    let content = file.bytes().await?;
    storage::disk(&upload_disk().await?)?
        .put(&format!("{directory}/{name}"), content)
        .await?;

    Ok(Json(json!({
        "token": token,
        "name": name,
        "size": file.size(),
        "mime_type": file.content_type().unwrap_or("application/octet-stream"),
    }))
    .into_response())
}

#[derive(Clone)]
pub(crate) struct UploadDisk(pub String);

async fn upload_disk() -> laravel::Result<String> {
    let disk = laravel::resolve::<UploadDisk>().await?;

    Ok(disk.0.clone())
}

async fn resolve_staged(
    user: &str,
    resource: &str,
    attribute: &str,
    token: &str,
) -> laravel::Result<Option<StagedUpload>> {
    let disk_name = upload_disk().await?;
    let disk = storage::disk(&disk_name)?;
    let directory = staging_directory(user, resource, attribute, token);
    if !disk.directory_exists(&directory).await? {
        return Ok(None);
    }
    let keys: Vec<String> = disk.files(&directory).try_collect().await?;
    let Some(found) = keys.into_iter().next() else {
        return Ok(None);
    };
    let key = match found.starts_with(&directory) {
        true => found,
        false => format!("{directory}/{found}"),
    };
    let modified = disk.last_modified(&key).await?;
    let expired = modified
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age > STAGING_LIFETIME);
    if expired {
        return Ok(None);
    }
    let content = disk.get(&key).await?;

    Ok(Some(StagedUpload {
        token: token.to_owned(),
        name: key.rsplit('/').next().unwrap_or_default().to_owned(),
        mime_type: sniffed(&content),
        disk: disk_name,
        key,
        size: content.len() as u64,
    }))
}

fn input_error<M: Model, U>(field: &Field<M, U>) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field.attribute.to_owned(), invalid_message(field));

    errors.into()
}

pub(crate) async fn save<M: Model, U: Authenticatable + Clone>(
    user: &U,
    resource: &str,
    field: &Field<M, U>,
    record: M,
    references: Vec<Value>,
) -> laravel::Result<()> {
    let Some(media) = field.media_parts() else {
        return Ok(());
    };
    let current = (media.hooks.load)(user.clone(), record.clone()).await?;
    let mut slots = Vec::with_capacity(references.len());
    for reference in references {
        if let Some(token) = reference.get("upload").and_then(Value::as_str) {
            let Some(staged) =
                resolve_staged(&owner_of(user), resource, field.attribute, token).await?
            else {
                return Err(input_error(field));
            };
            slots.push(MediaSlot::Added(staged));
            continue;
        }
        let Some(id) = reference.get("id").and_then(Value::as_i64) else {
            return Err(input_error(field));
        };
        if !current.iter().any(|item| item.id == id) {
            return Err(input_error(field));
        }
        slots.push(MediaSlot::Kept(id));
    }

    (media.hooks.sync)(user.clone(), record, slots).await
}

pub(crate) async fn append<M: Model, U: Authenticatable + Clone>(
    user: &U,
    resource: &str,
    field: &Field<M, U>,
    record: M,
    references: Vec<Value>,
) -> laravel::Result<()> {
    let Some(media) = field.media_parts() else {
        return Ok(());
    };
    let current = (media.hooks.load)(user.clone(), record.clone()).await?;
    let mut kept: Vec<Value> = current
        .iter()
        .map(|item| json!({ "id": item.id }))
        .collect();
    kept.extend(references);

    save(user, resource, field, record, kept).await
}

pub(crate) async fn clear_staged(user: &str, resource: &str, lists: &[(&'static str, Vec<Value>)]) {
    let Ok(disk_name) = upload_disk().await else {
        return;
    };
    let Ok(disk) = storage::disk(&disk_name) else {
        return;
    };
    for (attribute, references) in lists {
        for token in references
            .iter()
            .filter_map(|reference| reference.get("upload").and_then(Value::as_str))
        {
            disk.delete_directory(&staging_directory(user, resource, attribute, token))
                .await
                .ok();
        }
    }
}

pub(crate) async fn values<M: Model, U: Clone>(
    field: &Field<M, U>,
    user: &U,
    record: &M,
    base_url: &str,
) -> laravel::Result<Option<Value>> {
    let Some(media) = field.media_parts() else {
        return Ok(None);
    };
    let items = (media.hooks.load)(user.clone(), record.clone()).await?;
    let values = items
        .into_iter()
        .map(|item| {
            let url = format!("{base_url}/{}", item.id);
            let thumbnail = match item.thumbnail && field.component() != "file" {
                true => json!(format!("{url}/{THUMB}")),
                false => Value::Null,
            };

            json!({
                "id": item.id,
                "name": item.name,
                "size": item.size,
                "mime_type": item.mime_type,
                "url": url,
                "thumbnail_url": thumbnail,
            })
        })
        .collect();

    Ok(Some(Value::Array(values)))
}

pub(crate) async fn open<M: Model, U: Clone>(
    fields: &[Field<M, U>],
    user: &U,
    record: &M,
    media_id: i64,
    conversion: &str,
) -> laravel::Result<Response> {
    for field in fields.iter().filter(|field| field.shows_on(View::Detail)) {
        let Some(media) = field.media_parts() else {
            continue;
        };
        let items = (media.hooks.load)(user.clone(), record.clone()).await?;
        let Some(item) = items.iter().find(|item| item.id == media_id) else {
            continue;
        };
        if conversion == THUMB && (!item.thumbnail || field.component() == "file") {
            break;
        }

        let response = (media.hooks.open)(
            user.clone(),
            record.clone(),
            media_id,
            conversion.to_owned(),
        )
        .await?;

        return Ok(guarded(response, item));
    }

    Err(laravel::abort(404))
}

const INLINE_MIME_TYPES: [&str; 6] = [
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/avif",
    "application/pdf",
];

fn guarded(mut response: Response, item: &MediaItem) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    if INLINE_MIME_TYPES.contains(&item.mime_type.as_str()) {
        return response;
    }
    let disposition = HeaderValue::from_str(&attachment(&item.name))
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));
    headers.insert(header::CONTENT_DISPOSITION, disposition);

    response
}

fn attachment(name: &str) -> String {
    let plain = name
        .chars()
        .all(|character| (' '..='~').contains(&character) && character != '"' && character != '\\');
    if plain {
        return format!("attachment; filename=\"{name}\"");
    }
    let encoded: String = name
        .bytes()
        .map(
            |byte| match byte.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&byte) {
                true => (byte as char).to_string(),
                false => format!("%{byte:02X}"),
            },
        )
        .collect();

    format!("attachment; filename*=utf-8''{encoded}")
}

#[derive(Deserialize)]
pub(crate) struct MediaParams {
    key: String,
    id: String,
    media: String,
    conversion: Option<String>,
}

pub(crate) async fn show<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<MediaParams>,
) -> laravel::Result<Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let (Ok(id), Ok(media)) = (params.id.parse::<u64>(), params.media.parse::<i64>()) else {
        laravel::abort!(404);
    };
    let conversion = params.conversion.unwrap_or_default();
    if !conversion.is_empty() && conversion != THUMB {
        laravel::abort!(404);
    }

    resource.serve_media(&user, id, media, conversion).await
}
