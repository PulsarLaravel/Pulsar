use laravel::auth::Access;
use laravel::db::{Builder, Values};
use laravel::http::IntoResponse;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;
use panel::{Field, MediaHooks, MediaItem, MediaSlot, Resource};
use serde_json::{Value, json};

use app::admin::CompaniesResource;
use app::models::{Company, User};
use app::seeders;

const LOGO: &[u8] = include_bytes!("../../docs/fleet-media/acme-logo.png");

const SAMPLE_PDF: &str = "%PDF-1.4\n1 0 obj << /Type /Catalog >> endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n";

const FIRST_ID: i64 = 1001;

struct Stored {
    id: i64,
    name: String,
    path: String,
}

fn directory(company: u64, field: &str) -> String {
    format!("test-media/{company}/{field}")
}

async fn stored(company: u64, field: &str) -> laravel::Result<Vec<Stored>> {
    let mut paths: Vec<String> = storage::disk("local")?
        .files(&directory(company, field))
        .try_collect()
        .await?;
    paths.sort();

    Ok(paths
        .into_iter()
        .filter_map(|path| {
            let file = path.rsplit('/').next()?.to_owned();
            let mut parts = file.splitn(3, '-');
            let _order = parts.next()?;
            let id = parts.next()?.parse().ok()?;
            let name = parts.next()?.to_owned();

            Some(Stored { id, name, path })
        })
        .collect())
}

async fn next_id() -> laravel::Result<i64> {
    let disk = storage::disk("local")?;
    let current = match disk.get("test-media/next").await {
        Ok(bytes) => String::from_utf8_lossy(&bytes).parse().unwrap_or(FIRST_ID),
        Err(_) => FIRST_ID,
    };
    disk.put("test-media/next", (current + 1).to_string()).await?;

    Ok(current)
}

fn mime_of(name: &str) -> &'static str {
    if name.ends_with(".png") {
        return "image/png";
    }
    if name.ends_with(".html") {
        return "text/html";
    }

    "application/pdf"
}

fn hooks(field: &'static str) -> MediaHooks<Company, User> {
    MediaHooks::new(
        move |_user: User, company: Company| async move {
            let disk = storage::disk("local")?;
            let mut items = Vec::new();
            for media in stored(company.id, field).await? {
                let size = disk.size(&media.path).await?;
                items.push(MediaItem {
                    id: media.id,
                    size,
                    mime_type: mime_of(&media.name).to_owned(),
                    thumbnail: media.name.ends_with(".png"),
                    name: media.name,
                });
            }

            Ok(items)
        },
        move |_user: User, company: Company, slots: Vec<MediaSlot>| async move {
            let disk = storage::disk("local")?;
            let current = stored(company.id, field).await?;
            let mut next = Vec::new();
            for slot in slots {
                match slot {
                    MediaSlot::Kept(id) => {
                        let Some(media) = current.iter().find(|media| media.id == id) else {
                            continue;
                        };
                        next.push((id, media.name.clone(), disk.get(&media.path).await?));
                    }
                    MediaSlot::Added(upload) => {
                        let content = storage::disk(&upload.disk)?.get(&upload.key).await?;
                        next.push((next_id().await?, upload.name, content));
                    }
                }
            }
            disk.delete_directory(&directory(company.id, field)).await?;
            for (order, (id, name, content)) in next.into_iter().enumerate() {
                disk.put(
                    &format!("{}/{order:03}-{id}-{name}", directory(company.id, field)),
                    content,
                )
                .await?;
            }

            Ok(())
        },
        move |_user: User, company: Company, id: i64, conversion: String| async move {
            let disk = storage::disk("local")?;
            for media in stored(company.id, field).await? {
                if media.id == id {
                    let content = disk.get(&media.path).await?;

                    return Ok(format!("{conversion}:{}", String::from_utf8_lossy(&content)).into_response());
                }
            }

            Err(laravel::abort(404))
        },
    )
}

struct MediaCompanies;

impl Resource for MediaCompanies {
    type Model = Company;
    type User = User;

    const KEY: &'static str = "companies";
    const LABEL: &'static str = "Companies";
    const NAME: &'static str = "Company";

    fn fields() -> Vec<Field<Company, User>> {
        let mut fields = CompaniesResource::fields();
        fields.push(Field::image("Emblem", "emblem", hooks("emblem")).accept(["image/png", "image/jpeg"]));
        fields.push(
            Field::images("Gallery", "gallery", hooks("gallery"))
                .accept(["image/png"])
                .max_files(2),
        );
        fields.push(Field::file("Dossier", "dossier", hooks("dossier")));
        fields.push(
            Field::file("Brochure", "brochure", hooks("brochure"))
                .accept(["application/pdf"])
                .max_size(2048),
        );

        fields
    }

    fn query() -> Builder<Company> {
        CompaniesResource::query()
    }

    fn record_id(company: &Company) -> u64 {
        company.id
    }

    fn title(company: &Company) -> String {
        CompaniesResource::title(company)
    }

    async fn scope(user: &User, query: Builder<Company>) -> laravel::Result<Builder<Company>> {
        CompaniesResource::scope(user, query).await
    }

    async fn defaults(user: &User, values: Values) -> laravel::Result<Values> {
        CompaniesResource::defaults(user, values).await
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        CompaniesResource::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        CompaniesResource::create(user).await
    }

    async fn view(user: &User, company: &Company) -> laravel::Result<Access> {
        CompaniesResource::view(user, company).await
    }

    async fn update(user: &User, company: &Company) -> laravel::Result<Access> {
        CompaniesResource::update(user, company).await
    }

    async fn delete(user: &User, company: &Company) -> laravel::Result<Access> {
        CompaniesResource::delete(user, company).await
    }
}

fn media_panel() -> panel::PanelServiceProvider<User> {
    panel::PanelServiceProvider::new()
        .name("Fleet Rust")
        .replacing_inertia::<app::http::middleware::HandleInertiaRequests>()
        .resource::<app::admin::VehiclesResource>()
        .resource::<MediaCompanies>()
        .resource::<app::admin::DriversResource>()
        .resource::<app::admin::LocationsResource>()
        .resource::<app::admin::ReservationsResource>()
        .resource::<app::admin::UnavailabilitiesResource>()
        .resource::<app::admin::UsersResource>()
        .activity::<app::admin::FleetActivity>()
        .tool::<app::admin::FindAvailableVehicles>()
        .permissions::<app::admin::FleetPermissions>()
        .teams(app::admin::teams)
        .gate(|_user: &User| panel::team_id().is_some())
}

fn app_with_media_companies() -> Application {
    app::testing::configure_with(media_panel()).create()
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn page_at(app: &Application, user: &User, path: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK: {}", response.text());

    serde_json::from_str(&response.text()).expect("a page object")
}

fn values_of(page: &Value) -> Value {
    if page["props"]["record"].is_object() {
        return page["props"]["record"]["values"].clone();
    }

    page["props"]["values"].clone()
}

fn descriptor(page: &Value, attribute: &str) -> Value {
    page["props"]["fields"]
        .as_array()
        .expect("fields are a list")
        .iter()
        .find(|field| field["attribute"] == attribute)
        .cloned()
        .unwrap_or(Value::Null)
}

async fn stage(app: &Application, user: &User, field: &str, file: Attachment) -> Value {
    let response = app
        .post(format!("/admin/uploads/companies/{field}"))
        .acting_as(user)
        .attach("file", file)
        .await;
    assert_eq!(response.status(), 200, "upload: {}", response.text());

    response.json()
}

fn logo() -> Attachment {
    Attachment::from_data(LOGO.to_vec(), "acme.png")
}

fn upload_of(staged: &Value) -> Value {
    json!([{ "upload": staged["token"] }])
}

#[laravel::test(app = app_with_media_companies)]
async fn uploading_stages_the_file(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let staged = stage(&app, &admin, "emblem", logo()).await;

    assert_eq!(staged["token"].as_str().map(str::len), Some(64));
    assert_eq!(staged["name"], "acme.png");
    assert_eq!(staged["mime_type"], "image/png");
    assert_eq!(staged["size"], LOGO.len());
    let page = page_at(&app, &admin, "/admin/resources/companies/1/edit").await;
    let emblem = descriptor(&page, "emblem");
    assert_eq!(emblem["component"], "image");
    assert_eq!(emblem["upload_url"], "/admin/uploads/companies/emblem");
    assert_eq!(emblem["max_size"], 10_485_760);
    assert_eq!(emblem["accept"], json!(["image/png", "image/jpeg"]));
    assert_eq!(descriptor(&page, "gallery")["max_files"], 2);
    Ok(())
}

#[laravel::test(app = app_with_media_companies)]
async fn upload_judges_the_type_from_the_bytes(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .post("/admin/uploads/companies/brochure")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(LOGO.to_vec(), "brochure.pdf"))
        .await;

    assert_eq!(response.status(), 422);
    assert_eq!(
        response.json()["errors"]["file"],
        "The file field must be a file of type: pdf."
    );
    Ok(())
}

#[laravel::test(app = app_with_media_companies)]
async fn upload_refuses_large_and_missing_files(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let large = format!("{SAMPLE_PDF}{}", " ".repeat(3000));

    let too_large = app
        .post("/admin/uploads/companies/brochure")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(large.into_bytes(), "brochure.pdf"))
        .await;
    let missing = app
        .post("/admin/uploads/companies/brochure")
        .acting_as(&admin)
        .form([("note", "no file")])
        .await;

    assert_eq!(too_large.status(), 422);
    assert_eq!(
        too_large.json()["errors"]["file"],
        "The file field must not be greater than 2 kilobytes."
    );
    assert_eq!(missing.status(), 422);
    assert_eq!(missing.json()["errors"]["file"], "The file field is required.");
    Ok(())
}

#[laravel::test(app = app_with_media_companies)]
async fn uploading_to_a_field_that_isnt_media_is_forbidden(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/uploads/companies/name")
        .acting_as(&admin)
        .attach("file", logo())
        .await
        .assert_status(403);
    app.post("/admin/uploads/drivers/photo")
        .acting_as(&admin)
        .attach("file", logo())
        .await
        .assert_status(403);
    app.post("/admin/uploads/nowhere/emblem")
        .acting_as(&admin)
        .attach("file", logo())
        .await
        .assert_status(404);
    Ok(())
}

#[laravel::test(app = app_with_media_companies)]
async fn saving_attaches_uploads_and_the_panel_serves_them(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let staged = stage(&app, &admin, "emblem", logo()).await;

    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "emblem": upload_of(&staged) }))
        .await
        .assert_redirect_to("/admin/resources/companies/1");

    let page = page_at(&app, &admin, "/admin/resources/companies/1").await;
    assert_eq!(
        values_of(&page)["emblem"],
        json!([{
            "id": FIRST_ID,
            "name": "acme.png",
            "size": LOGO.len(),
            "mime_type": "image/png",
            "url": "/admin/resources/companies/1/media/1001",
            "thumbnail_url": "/admin/resources/companies/1/media/1001/thumb",
        }])
    );
    let thumbnail = app
        .get("/admin/resources/companies/1/media/1001/thumb")
        .acting_as(&admin)
        .await;
    assert_eq!(thumbnail.status(), 200);
    assert!(thumbnail.text().starts_with("thumb:"));
    let original = app
        .get("/admin/resources/companies/1/media/1001")
        .acting_as(&admin)
        .await;
    assert_eq!(original.status(), 200);
    assert!(original.text().starts_with(':'));
    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "emblem": upload_of(&staged) }))
        .await
        .assert_status(422);
    Ok(())
}

#[laravel::test(app = app_with_media_companies)]
async fn removing_and_keeping_media(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let first = stage(&app, &admin, "gallery", Attachment::from_data(LOGO.to_vec(), "one.png")).await;
    let second = stage(&app, &admin, "gallery", Attachment::from_data(LOGO.to_vec(), "two.png")).await;
    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "gallery": [{ "upload": first["token"] }, { "upload": second["token"] }] }))
        .await
        .assert_redirect_to("/admin/resources/companies/1");

    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "gallery": [{ "id": FIRST_ID + 1 }] }))
        .await
        .assert_redirect_to("/admin/resources/companies/1");

    let page = page_at(&app, &admin, "/admin/resources/companies/1").await;
    let gallery = values_of(&page)["gallery"].clone();
    assert_eq!(gallery.as_array().map(Vec::len), Some(1));
    assert_eq!(gallery[0]["name"], "two.png");
    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "gallery": [] }))
        .await
        .assert_redirect_to("/admin/resources/companies/1");
    assert!(stored(1, "gallery").await?.is_empty());
    Ok(())
}

#[laravel::test(app = app_with_media_companies)]
async fn a_failed_save_attaches_nothing_and_the_token_still_works(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let staged = stage(&app, &admin, "emblem", logo()).await;

    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "name": "", "emblem": upload_of(&staged) }))
        .await
        .assert_status(422);

    assert!(stored(1, "emblem").await?.is_empty());
    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "emblem": upload_of(&staged) }))
        .await
        .assert_redirect_to("/admin/resources/companies/1");
    Ok(())
}

#[laravel::test(app = app_with_media_companies)]
async fn foreign_tokens_and_ids_are_invalid(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;
    let theirs = stage(&app, &coordinator, "emblem", logo()).await;
    let elsewhere = stage(&app, &admin, "gallery", Attachment::from_data(LOGO.to_vec(), "one.png")).await;
    let globex = stage(&app, &admin, "emblem", logo()).await;
    app.put("/admin/resources/companies/2")
        .acting_as(&admin)
        .json(json!({ "emblem": upload_of(&globex) }))
        .await
        .assert_redirect_to("/admin/resources/companies/2");

    for (name, item) in [
        ("another user's token", json!({ "upload": theirs["token"] })),
        ("another field's token", json!({ "upload": elsewhere["token"] })),
        ("an unknown token", json!({ "upload": "ab".repeat(32) })),
        ("another record's media", json!({ "id": FIRST_ID })),
        ("a malformed item", json!({ "url": "/x" })),
    ] {
        let response = app
            .put("/admin/resources/companies/1")
            .acting_as(&admin)
            .json(json!({ "emblem": [item] }))
            .await;
        assert_eq!(response.status(), 422, "{name}");
        assert!(
            response.text().contains("The selected emblem is invalid."),
            "{name}: {}",
            response.text()
        );
    }
    assert!(stored(1, "emblem").await?.is_empty());
    Ok(())
}

#[laravel::test(app = app_with_media_companies)]
async fn too_many_media_items_are_refused(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let first = stage(&app, &admin, "emblem", logo()).await;
    let second = stage(&app, &admin, "emblem", logo()).await;

    let response = app
        .put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "emblem": [{ "upload": first["token"] }, { "upload": second["token"] }] }))
        .await;

    assert_eq!(response.status(), 422);
    assert!(
        response
            .text()
            .contains("The emblem field must not have more than 1 items.")
    );
    Ok(())
}

#[laravel::test(app = app_with_media_companies)]
async fn serving_media_keeps_to_the_record_and_its_scope(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;
    let staged = stage(&app, &admin, "emblem", logo()).await;
    app.put("/admin/resources/companies/2")
        .acting_as(&admin)
        .json(json!({ "emblem": upload_of(&staged) }))
        .await
        .assert_redirect_to("/admin/resources/companies/2");

    app.get("/admin/resources/companies/2/media/1001")
        .acting_as(&coordinator)
        .await
        .assert_status(404);
    app.get("/admin/resources/companies/1/media/1001")
        .acting_as(&admin)
        .await
        .assert_status(404);
    app.get("/admin/resources/companies/2/media/1001/poster")
        .acting_as(&admin)
        .await
        .assert_status(404);
    app.get("/admin/resources/companies/2/media/1001")
        .acting_as(&admin)
        .await
        .assert_status(200);
    Ok(())
}

#[laravel::test(app = app_with_media_companies)]
async fn repeated_media_items_are_invalid(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let first = stage(&app, &admin, "gallery", Attachment::from_data(LOGO.to_vec(), "one.png")).await;
    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "gallery": upload_of(&first) }))
        .await
        .assert_redirect_to("/admin/resources/companies/1");
    let second = stage(&app, &admin, "gallery", Attachment::from_data(LOGO.to_vec(), "two.png")).await;

    for (name, items) in [
        ("a repeated id", json!([{ "id": FIRST_ID }, { "id": FIRST_ID }])),
        (
            "a repeated token",
            json!([{ "upload": second["token"] }, { "upload": second["token"] }]),
        ),
    ] {
        let response = app
            .put("/admin/resources/companies/1")
            .acting_as(&admin)
            .json(json!({ "gallery": items }))
            .await;
        assert_eq!(response.status(), 422, "{name}: {}", response.text());
        assert!(response.text().contains("The selected gallery is invalid."), "{name}");
    }
    assert_eq!(stored(1, "gallery").await?.len(), 1);
    Ok(())
}

#[laravel::test(app = app_with_media_companies)]
async fn only_images_and_pdfs_are_served_inline(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let page = stage(
        &app,
        &admin,
        "dossier",
        Attachment::from_data(
            b"<!DOCTYPE html><html><body><script>alert(1)</script></body></html>".to_vec(),
            "page.html",
        ),
    )
    .await;
    let emblem = stage(&app, &admin, "emblem", logo()).await;
    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "dossier": upload_of(&page), "emblem": upload_of(&emblem) }))
        .await
        .assert_redirect_to("/admin/resources/companies/1");

    let image = app
        .get("/admin/resources/companies/1/media/1001")
        .acting_as(&admin)
        .await;
    let html = app
        .get("/admin/resources/companies/1/media/1002")
        .acting_as(&admin)
        .await;

    assert!(
        html.header("content-disposition")
            .unwrap_or_default()
            .starts_with("attachment"),
        "html disposition = {:?}",
        html.header("content-disposition")
    );
    assert!(
        !image
            .header("content-disposition")
            .unwrap_or_default()
            .starts_with("attachment")
    );
    assert_eq!(html.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(image.header("x-content-type-options"), Some("nosniff"));
    Ok(())
}
