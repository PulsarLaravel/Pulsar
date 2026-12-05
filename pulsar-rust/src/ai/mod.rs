pub mod anthropic;

use std::collections::BTreeMap;
use std::sync::Arc;

use laravel::auth::{Auth, Authenticatable};
use laravel::container::Inject;
use laravel::db::Values;
use laravel::http::sse::{Event, EventStream, Sender};
use laravel::http::{IntoResponse, StatusCode};
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::resource::{BoxFuture, Registry};
use crate::share::Describe;
use crate::tool::CustomTools;
use crate::tools::{self, Found};

const MAX_STEPS: usize = 10;
const MAX_TEXT: usize = 4000;
const TITLE_LENGTH: usize = 60;
const UNAVAILABLE: &str = "The assistant is unavailable right now.";
const REFUSED: &str = "The assistant can't help with that.";
const CUT_OFF: &str = "The answer was cut off.";
const STEP_LIMIT: &str = "The assistant stopped after 10 steps.";
const CANCELLED: &str = "The admin cancelled this action.";
const CUT_OFF_CALL: &str = "The answer was cut off before this call ran.";
const INVALID_INPUT: &str = "The tool input wasn't valid JSON.";

const SYSTEM_PROMPT: &str = "You are the assistant in {name}, an admin panel. You act as the signed-in admin and can only read or change data through the tools you are given, which apply the admin's own permissions. Look things up with tools instead of guessing, and ask a short question when a request is ambiguous. Tools that change data run only after the admin confirms them in the panel. Keep answers short. Each user message starts with a <context> block describing the page the admin is on; it isn't part of their request.";

#[derive(Clone, Debug)]
pub struct Request {
    pub system: String,
    pub tools: Vec<Value>,
    pub messages: Vec<Value>,
}

#[derive(Clone, Debug, Default)]
pub struct Response {
    pub content: Vec<Value>,
    pub stop_reason: String,
    pub invalid: Vec<String>,
}

pub type TextSink<'a> = &'a (dyn Fn(String) -> BoxFuture<'static, ()> + Send + Sync);

pub trait Provider: Send + Sync + 'static {
    fn respond<'a>(
        &'a self,
        request: Request,
        text: TextSink<'a>,
    ) -> BoxFuture<'a, laravel::Result<Response>>;
}

pub(crate) struct Settings<U> {
    pub provider: Arc<dyn Provider>,
    pub name: String,
    pub describe: Option<Describe<U>>,
}

#[model(table = "panel_conversations")]
pub(crate) struct PanelConversation {
    pub id: u64,
    pub user_id: String,
    pub team_id: Option<String>,
    pub resource: String,
    pub title: String,
    pub pending: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "panel_messages")]
pub(crate) struct PanelMessage {
    pub id: u64,
    pub conversation_id: u64,
    pub role: String,
    pub content: String,
    pub display: String,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PageContext {
    resource: String,
    record: Option<u64>,
    search: String,
    filters: BTreeMap<String, String>,
}

impl PageContext {
    fn from(value: &Value) -> Self {
        let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
        let filters = value["filters"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(name, filter)| {
                filter
                    .as_str()
                    .map(|filter| (name.clone(), filter.to_owned()))
            })
            .collect();

        Self {
            resource: text("resource"),
            record: value["record"].as_u64(),
            search: text("search"),
            filters,
        }
    }
}

fn invalid(field: &str, message: impl Into<String>) -> Response422 {
    Response422(
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "message": "The given data was invalid.", "errors": { field: [message.into()] } })),
        )
            .into_response(),
    )
}

pub(crate) struct Response422(laravel::http::Response);

fn owner<U: Authenticatable>(user: &U) -> String {
    crate::media::owner_of(user)
}

async fn owned<U: Authenticatable>(
    user: &U,
    id: u64,
) -> laravel::Result<Option<PanelConversation>> {
    let found = PanelConversation::query()
        .filter(PanelConversation::id.eq(id))
        .filter(PanelConversation::user_id.eq(owner(user)))
        .first()
        .await?;

    Ok(found.filter(|conversation| conversation.team_id == crate::team_id()))
}

async fn messages(conversation: u64) -> laravel::Result<Vec<PanelMessage>> {
    PanelMessage::query()
        .filter(PanelMessage::conversation_id.eq(conversation))
        .order_by(PanelMessage::id.asc())
        .get()
        .await
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Array(Vec::new()))
}

fn transcript(rows: &[PanelMessage]) -> Vec<Value> {
    rows.iter()
        .flat_map(|row| parsed(&row.display).as_array().cloned().unwrap_or_default())
        .collect()
}

#[laravel::query]
pub(crate) struct ConversationQuery {
    resource: Option<String>,
}

pub(crate) async fn conversation<U: Authenticatable>(
    auth: Auth<U>,
    Query(query): Query<ConversationQuery>,
) -> laravel::Result<laravel::http::Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let found = PanelConversation::query()
        .filter(PanelConversation::user_id.eq(owner(&user)))
        .filter(PanelConversation::resource.eq(query.resource.unwrap_or_default()))
        .order_by(PanelConversation::updated_at.desc())
        .order_by(PanelConversation::id.desc())
        .get()
        .await?
        .into_iter()
        .find(|conversation| conversation.team_id == crate::team_id());
    let Some(found) = found else {
        return Ok(Json(json!({ "conversation": null })).into_response());
    };
    let rows = messages(found.id).await?;

    Ok(Json(json!({
        "conversation": {
            "id": found.id,
            "title": found.title,
            "pending": found.pending.is_some(),
            "transcript": transcript(&rows),
        }
    }))
    .into_response())
}

pub(crate) async fn send<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    custom: Inject<CustomTools<U>>,
    settings: Inject<Settings<U>>,
    Json(body): Json<Map<String, Value>>,
) -> laravel::Result<laravel::http::Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let text = body
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned();
    if text.is_empty() {
        return Ok(invalid("text", "The text field is required.").0);
    }
    if text.chars().count() > MAX_TEXT {
        return Ok(invalid(
            "text",
            format!("The text field must not be greater than {MAX_TEXT} characters."),
        )
        .0);
    }
    let page = PageContext::from(body.get("context").unwrap_or(&Value::Null));
    let mut conversation = 0;
    if let Some(id) = body.get("conversation").and_then(Value::as_u64) {
        let Some(found) = owned(&user, id).await? else {
            laravel::abort!(404);
        };
        if found.pending.is_some() {
            return Ok(invalid("text", "Confirm or cancel the waiting action first.").0);
        }
        conversation = found.id;
    }
    let context = context_block(&settings, &resources, &custom, &user, &page).await?;
    if conversation == 0 {
        conversation = start(&user, &page.resource, &text).await?;
    }
    append_user(
        conversation,
        vec![
            json!({ "type": "text", "text": context }),
            json!({ "type": "text", "text": text }),
        ],
        vec![json!({ "type": "user", "text": text })],
    )
    .await?;

    let state = Loop {
        resources: resources.clone().into(),
        custom: custom.clone().into(),
        settings: settings.clone().into(),
        user,
        conversation,
    };

    Ok(stream(state, None))
}

#[derive(Deserialize)]
pub(crate) struct ConfirmParams {
    id: String,
}

pub(crate) async fn confirm<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    custom: Inject<CustomTools<U>>,
    settings: Inject<Settings<U>>,
    Params(params): Params<ConfirmParams>,
    Json(body): Json<Map<String, Value>>,
) -> laravel::Result<laravel::http::Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let Ok(id) = params.id.parse::<u64>() else {
        laravel::abort!(404);
    };
    let Some(found) = owned(&user, id).await? else {
        laravel::abort!(404);
    };
    let decision = body
        .get("decision")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if decision != "confirm" && decision != "cancel" {
        return Ok(invalid("decision", "The selected decision is invalid.").0);
    }
    let Some(pending) = found.pending.clone() else {
        return Ok(invalid("decision", "Nothing is waiting for confirmation.").0);
    };
    PanelConversation::query()
        .filter(PanelConversation::id.eq(found.id))
        .update_values(
            Values::new()
                .set("pending", None::<String>)
                .set("updated_at", laravel::now().timestamp()),
        )
        .await?;
    let state = Loop {
        resources: resources.clone().into(),
        custom: custom.clone().into(),
        settings: settings.clone().into(),
        user,
        conversation: found.id,
    };

    Ok(stream(
        state,
        Some((parsed(&pending), decision == "confirm")),
    ))
}

struct Loop<U> {
    resources: Arc<Registry<U>>,
    custom: Arc<CustomTools<U>>,
    settings: Arc<Settings<U>>,
    user: U,
    conversation: u64,
}

fn stream<U: Authenticatable>(
    state: Loop<U>,
    decision: Option<(Value, bool)>,
) -> laravel::http::Response {
    EventStream::channel(async move |sse: Sender| {
        sse.send(Event::new(
            "conversation",
            Json(json!({ "id": state.conversation })),
        ))
        .await?;
        if let Some((pending, confirmed)) = decision {
            state.decide(&sse, pending, confirmed).await?;
        }
        state.run(&sse).await?;
        sse.send(Event::new("done", Json(json!({})))).await
    })
    .without_end_event()
    .into_response()
}

async fn start<U: Authenticatable>(user: &U, resource: &str, text: &str) -> laravel::Result<u64> {
    let title: String = text.chars().take(TITLE_LENGTH).collect();
    let now = laravel::now().timestamp();
    let id = laravel::db::table("panel_conversations")
        .insert_get_id(
            Values::new()
                .set("user_id", owner(user))
                .set("team_id", crate::team_id())
                .set("resource", resource.to_owned())
                .set("title", title)
                .set("created_at", now)
                .set("updated_at", now),
            "id",
        )
        .await?;

    Ok(id as u64)
}

async fn append(
    conversation: u64,
    role: &str,
    content: &Value,
    display: &Value,
) -> laravel::Result<u64> {
    let now = laravel::now().timestamp();
    PanelConversation::query()
        .filter(PanelConversation::id.eq(conversation))
        .update_values(Values::new().set("updated_at", now))
        .await?;
    let id = laravel::db::table("panel_messages")
        .insert_get_id(
            Values::new()
                .set("conversation_id", conversation as i64)
                .set("role", role.to_owned())
                .set("content", content.to_string())
                .set("display", display.to_string())
                .set("created_at", now),
            "id",
        )
        .await?;

    Ok(id as u64)
}

async fn append_user(
    conversation: u64,
    content: Vec<Value>,
    display: Vec<Value>,
) -> laravel::Result<()> {
    let rows = messages(conversation).await?;
    let last = rows.iter().filter(|row| row.role != "display").last();
    let Some(last) = last.filter(|row| row.role == "user") else {
        append(
            conversation,
            "user",
            &Value::Array(content),
            &Value::Array(display),
        )
        .await?;
        return Ok(());
    };
    let mut earlier = parsed(&last.content)
        .as_array()
        .cloned()
        .unwrap_or_default();
    earlier.extend(content);
    PanelMessage::query()
        .filter(PanelMessage::id.eq(last.id))
        .update_values(Values::new().set("content", Value::Array(earlier).to_string()))
        .await?;
    append(conversation, "display", &json!([]), &Value::Array(display)).await?;

    Ok(())
}

async fn set_display(message: u64, display: &[Value]) -> laravel::Result<()> {
    PanelMessage::query()
        .filter(PanelMessage::id.eq(message))
        .update_values(Values::new().set("display", Value::Array(display.to_vec()).to_string()))
        .await?;

    Ok(())
}

fn text_display(content: &[Value]) -> Vec<Value> {
    content
        .iter()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .filter(|text| !text.is_empty())
        .map(|text| json!({ "type": "text", "text": text }))
        .collect()
}

fn tool_uses(content: &[Value]) -> Vec<Value> {
    content
        .iter()
        .filter(|block| block["type"] == "tool_use")
        .cloned()
        .collect()
}

fn arguments_of(block: &Value) -> Map<String, Value> {
    block["input"].as_object().cloned().unwrap_or_default()
}

impl<U: Authenticatable> Loop<U> {
    async fn emit(&self, sse: &Sender, name: &str, data: Value) -> laravel::Result<()> {
        sse.send(Event::new(name, Json(data))).await
    }

    async fn notice(&self, sse: &Sender, text: &str) -> laravel::Result<()> {
        let block = json!({ "type": "notice", "text": text });
        append(
            self.conversation,
            "display",
            &json!([]),
            &json!([block.clone()]),
        )
        .await?;

        self.emit(sse, "notice", block).await
    }

    async fn history(&self) -> laravel::Result<Vec<Value>> {
        Ok(messages(self.conversation)
            .await?
            .iter()
            .filter(|row| row.role != "display")
            .map(|row| json!({ "role": row.role, "content": parsed(&row.content) }))
            .collect())
    }

    async fn run(&self, sse: &Sender) -> laravel::Result<()> {
        for _ in 0..MAX_STEPS {
            let request = Request {
                system: SYSTEM_PROMPT.replace("{name}", &self.settings.name),
                tools: tools::ai_tools(&self.resources, &self.custom, &self.user).await?,
                messages: self.history().await?,
            };
            let sender = sse.clone();
            let sink = move |delta: String| -> BoxFuture<'static, ()> {
                let sender = sender.clone();
                Box::pin(async move {
                    let _ = sender
                        .send(Event::new("text", Json(json!({ "text": delta }))))
                        .await;
                })
            };
            let response = match self.settings.provider.respond(request, &sink).await {
                Ok(response) => response,
                Err(error) => {
                    tracing::error!("panel: the AI provider failed: {error}");
                    return self.notice(sse, UNAVAILABLE).await;
                }
            };
            if self.answer(sse, response).await? {
                return Ok(());
            }
        }

        self.notice(sse, STEP_LIMIT).await
    }

    async fn answer(&self, sse: &Sender, response: Response) -> laravel::Result<bool> {
        if response.stop_reason == "refusal" {
            self.notice(sse, REFUSED).await?;
            return Ok(true);
        }
        if response.content.is_empty() {
            return Ok(true);
        }
        let display = text_display(&response.content);
        let message = append(
            self.conversation,
            "assistant",
            &Value::Array(response.content.clone()),
            &Value::Array(display.clone()),
        )
        .await?;
        let uses = tool_uses(&response.content);
        if response.stop_reason == "max_tokens" {
            if !uses.is_empty() {
                let results: Vec<Value> = uses
                    .iter()
                    .map(|block| json!({ "type": "tool_result", "tool_use_id": block["id"], "content": CUT_OFF_CALL, "is_error": true }))
                    .collect();
                append(
                    self.conversation,
                    "user",
                    &Value::Array(results),
                    &json!([]),
                )
                .await?;
            }
            self.notice(sse, CUT_OFF).await?;
            return Ok(true);
        }
        if response.stop_reason != "tool_use" || uses.is_empty() {
            return Ok(true);
        }

        self.use_tools(sse, message, display, uses, &response.invalid)
            .await
    }

    async fn execute(
        &self,
        sse: &Sender,
        block: &Value,
        title: &str,
        found: Option<&Found<U>>,
        problem: Option<String>,
    ) -> laravel::Result<(Value, Value)> {
        let id = block["id"].clone();
        let name = block["name"].as_str().unwrap_or_default();
        let (blocks, failed) = match (found, problem) {
            (Some(found), None) => {
                crate::teams::enter_ai_tool(name, self.conversation);
                found.execute(&self.user, arguments_of(block)).await?
            }
            (_, problem) => (tools::failure_blocks(problem.unwrap_or_default()), true),
        };
        let card = json!({ "type": "tool", "id": id, "name": name, "title": title, "blocks": blocks, "failed": failed });
        let result = json!({ "type": "tool_result", "tool_use_id": id, "content": Value::Array(blocks).to_string(), "is_error": failed });
        self.emit(sse, "tool", card.clone()).await?;

        Ok((card, result))
    }

    async fn use_tools(
        &self,
        sse: &Sender,
        message: u64,
        mut display: Vec<Value>,
        uses: Vec<Value>,
        invalid: &[String],
    ) -> laravel::Result<bool> {
        let mut results = Vec::new();
        let mut waiting = Vec::new();
        for block in &uses {
            let name = block["name"].as_str().unwrap_or_default();
            let id = block["id"].as_str().unwrap_or_default();
            let found = tools::find(&self.resources, &self.custom, name);
            let (title, problem) = match (&found, invalid.iter().any(|each| each == id)) {
                (_, true) => (name.to_owned(), Some(INVALID_INPUT.to_owned())),
                (None, false) => (name.to_owned(), Some(format!("Unknown tool \"{name}\"."))),
                (Some(found), false) => (found.title(), None),
            };
            if problem.is_none() && found.as_ref().is_some_and(|found| !found.read_only()) {
                waiting.push(json!({ "id": id, "name": name, "title": title, "arguments": arguments_of(block) }));
                continue;
            }
            let (card, result) = self
                .execute(sse, block, &title, found.as_ref(), problem)
                .await?;
            display.push(card);
            results.push(result);
        }
        if !waiting.is_empty() {
            let confirmation =
                json!({ "type": "confirmation", "tools": waiting, "state": "pending" });
            display.push(confirmation.clone());
            set_display(message, &display).await?;
            let pending = json!({ "message": message, "results": results, "waiting": waiting });
            PanelConversation::query()
                .filter(PanelConversation::id.eq(self.conversation))
                .update_values(Values::new().set("pending", Some(pending.to_string())))
                .await?;
            self.emit(sse, "confirmation", confirmation).await?;
            return Ok(true);
        }
        set_display(message, &display).await?;
        append(
            self.conversation,
            "user",
            &Value::Array(results),
            &json!([]),
        )
        .await?;

        Ok(false)
    }

    async fn decide(&self, sse: &Sender, pending: Value, confirmed: bool) -> laravel::Result<()> {
        let message = pending["message"].as_u64().unwrap_or_default();
        let Some(row) = PanelMessage::query()
            .filter(PanelMessage::id.eq(message))
            .first()
            .await?
        else {
            return Ok(());
        };
        let state = match confirmed {
            true => "confirmed",
            false => "cancelled",
        };
        let mut display = parsed(&row.display).as_array().cloned().unwrap_or_default();
        for block in &mut display {
            if block["type"] == "confirmation" && block["state"] == "pending" {
                block["state"] = json!(state);
            }
        }
        let mut results = pending["results"].as_array().cloned().unwrap_or_default();
        for waiting in pending["waiting"].as_array().cloned().unwrap_or_default() {
            let use_block = json!({ "id": waiting["id"], "name": waiting["name"], "input": waiting["arguments"] });
            if !confirmed {
                results.push(json!({ "type": "tool_result", "tool_use_id": waiting["id"], "content": CANCELLED, "is_error": true }));
                continue;
            }
            let name = waiting["name"].as_str().unwrap_or_default();
            let found = tools::find(&self.resources, &self.custom, name);
            let problem = found.is_none().then(|| format!("Unknown tool \"{name}\"."));
            let title = waiting["title"].as_str().unwrap_or(name).to_owned();
            let (card, result) = self
                .execute(sse, &use_block, &title, found.as_ref(), problem)
                .await?;
            display.push(card);
            results.push(result);
        }
        set_display(message, &display).await?;
        append(
            self.conversation,
            "user",
            &Value::Array(results),
            &json!([]),
        )
        .await?;

        Ok(())
    }
}

async fn context_block<U: Authenticatable>(
    settings: &Settings<U>,
    resources: &Registry<U>,
    custom: &CustomTools<U>,
    user: &U,
    page: &PageContext,
) -> laravel::Result<String> {
    let mut lines = vec!["<context>".to_owned()];
    if let Some(describe) = &settings.describe {
        let person = describe(user);
        if let (Some(name), Some(email)) = (person["name"].as_str(), person["email"].as_str()) {
            lines.push(format!("Admin: {name} <{email}>"));
        }
    }
    if let Some(label) = crate::teams::shared_teams()["current"]["label"].as_str() {
        lines.push(format!("Team: {label}"));
    }
    let resource = resources.find(&page.resource);
    if let Some(resource) = &resource {
        lines.push(format!("Page: {}", resource.label()));
        if let Some(record) = page.record
            && let Some(title) = resource.record_title(user, record).await?
        {
            lines.push(format!(
                "Record: {} #{record}, {title}",
                resource.singular_label().to_lowercase()
            ));
        }
    }
    if !page.search.is_empty() {
        lines.push(format!("Search: {}", page.search));
    }
    if !page.filters.is_empty() {
        let pairs: Vec<String> = page
            .filters
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        lines.push(format!("Filters: {}", pairs.join(", ")));
    }
    if resource.is_some() {
        let featured = tools::featured(resources, custom, user, &page.resource).await?;
        if !featured.is_empty() {
            lines.push(format!("Featured tools: {}", featured.join(", ")));
        }
    }
    lines.push("</context>".to_owned());

    Ok(lines.join("\n"))
}
