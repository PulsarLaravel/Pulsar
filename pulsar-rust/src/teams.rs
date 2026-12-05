use std::future::Future;
use std::sync::Arc;

use laravel::auth::{Auth, Authenticatable};
use laravel::container::Inject;
use laravel::context;
use laravel::http::{Next, Response};
use laravel::prelude::*;
use laravel::session::Session;
use laravel::validation::invalid;
use serde_json::{Map, Value, json};

use crate::resource::BoxFuture;

const TEAM_KEY: &str = "panel.team";
const TEAMS_KEY: &str = "panel.teams";
const SESSION_KEY: &str = "panel.team";
const IN_PANEL_KEY: &str = "panel.in_panel";
pub(crate) const USER_KEY: &str = "panel.user";
const TOOL_KEY: &str = "panel.tool";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Team {
    pub id: String,
    pub label: String,
}

impl Team {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

pub(crate) type TeamsHook<U> =
    Arc<dyn Fn(U) -> BoxFuture<'static, laravel::Result<Vec<Team>>> + Send + Sync>;

pub(crate) type ActionGate<U> = Arc<
    dyn Fn(U, &'static str, &'static str) -> BoxFuture<'static, laravel::Result<bool>>
        + Send
        + Sync,
>;

pub(crate) type ActionRan<U> = Arc<
    dyn Fn(U, &'static str, &'static str, u64) -> BoxFuture<'static, laravel::Result<()>>
        + Send
        + Sync,
>;

pub(crate) type MarkdownRenderer =
    Arc<dyn Fn(String) -> BoxFuture<'static, laravel::Result<String>> + Send + Sync>;

#[derive(Clone)]
pub(crate) struct Markdown(pub Option<MarkdownRenderer>);

pub(crate) async fn markdown_renderer() -> laravel::Result<Option<MarkdownRenderer>> {
    let markdown = laravel::resolve::<Markdown>().await?;

    Ok(markdown.0.clone())
}

pub(crate) type RequestHook =
    Arc<dyn Fn() -> BoxFuture<'static, laravel::Result<()>> + Send + Sync>;

pub(crate) type ToolGate<U> =
    Arc<dyn Fn(U, &'static str) -> BoxFuture<'static, laravel::Result<bool>> + Send + Sync>;

pub(crate) struct Hooks<U> {
    pub teams: Option<TeamsHook<U>>,
    pub action_gate: Option<ActionGate<U>>,
    pub action_ran: Option<ActionRan<U>>,
    pub tool_gate: Option<ToolGate<U>>,
}

impl<U> Clone for Hooks<U> {
    fn clone(&self) -> Self {
        Self {
            teams: self.teams.clone(),
            action_gate: self.action_gate.clone(),
            action_ran: self.action_ran.clone(),
            tool_gate: self.tool_gate.clone(),
        }
    }
}

pub(crate) fn teams_hook<U, F, Fut>(teams: F) -> TeamsHook<U>
where
    F: Fn(U) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = laravel::Result<Vec<Team>>> + Send + 'static,
{
    Arc::new(move |user| Box::pin(teams(user)))
}

pub(crate) fn action_gate<U, F, Fut>(gate: F) -> ActionGate<U>
where
    F: Fn(U, &'static str, &'static str) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = laravel::Result<bool>> + Send + 'static,
{
    Arc::new(move |user, resource, action| Box::pin(gate(user, resource, action)))
}

#[cfg(feature = "spatie-permission")]
pub(crate) fn tool_gate<U, F, Fut>(gate: F) -> ToolGate<U>
where
    F: Fn(U, &'static str) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = laravel::Result<bool>> + Send + 'static,
{
    Arc::new(move |user, name| Box::pin(gate(user, name)))
}

pub(crate) async fn tool_allowed<U: Authenticatable>(
    user: &U,
    name: &'static str,
) -> laravel::Result<bool> {
    let hooks = laravel::resolve::<Hooks<U>>().await?;
    let Some(gate) = &hooks.tool_gate else {
        return Ok(true);
    };

    gate(user.clone(), name).await
}

pub(crate) fn action_ran<U, F, Fut>(ran: F) -> ActionRan<U>
where
    F: Fn(U, &'static str, &'static str, u64) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = laravel::Result<()>> + Send + 'static,
{
    Arc::new(move |user, resource, action, id| Box::pin(ran(user, resource, action, id)))
}

pub(crate) fn chained<U: Clone + Send + 'static>(
    first: Option<ActionRan<U>>,
    then: ActionRan<U>,
) -> ActionRan<U> {
    let Some(first) = first else {
        return then;
    };

    Arc::new(move |user: U, resource, action, id| {
        let first = first.clone();
        let then = then.clone();
        Box::pin(async move {
            first(user.clone(), resource, action, id).await?;
            then(user, resource, action, id).await
        })
    })
}

pub(crate) async fn action_ran_hook<U: Authenticatable>() -> laravel::Result<Option<ActionRan<U>>> {
    let hooks = laravel::resolve::<Hooks<U>>().await?;

    Ok(hooks.action_ran.clone())
}

pub(crate) fn enter_panel() {
    context::add_hidden(IN_PANEL_KEY, true);
}

pub(crate) fn share_teams(current: Option<&Team>, teams: &[Team]) {
    context::add_hidden(TEAMS_KEY, describe(current, teams));
}

pub(crate) fn enter_tool(source: &str, name: &str) {
    context::add_hidden(TOOL_KEY, json!({ "source": source, "name": name }));
}

pub(crate) fn enter_ai_tool(name: &str, conversation: u64) {
    context::add_hidden(
        TOOL_KEY,
        json!({ "source": "ai", "name": name, "conversation": conversation }),
    );
}

pub fn tool_conversation() -> Option<u64> {
    let call: Value = context::get_hidden(TOOL_KEY)?;

    call["conversation"].as_u64()
}

pub fn tool_call() -> Option<(String, String)> {
    let call: Value = context::get_hidden(TOOL_KEY)?;

    Some((
        call["source"].as_str()?.to_owned(),
        call["name"].as_str()?.to_owned(),
    ))
}

pub fn in_panel() -> bool {
    context::get_hidden(IN_PANEL_KEY).unwrap_or(false)
}

pub fn panel_user_id() -> Option<String> {
    let id: Value = context::get_hidden(USER_KEY)?;
    match id {
        Value::String(text) => Some(text),
        Value::Null => None,
        other => Some(other.to_string()),
    }
}

pub fn team_id() -> Option<String> {
    context::get_hidden(TEAM_KEY)
}

pub fn set_team(team: impl Into<String>) {
    context::add_hidden(TEAM_KEY, team.into());
}

pub(crate) fn shared_teams() -> Value {
    context::get_hidden(TEAMS_KEY).unwrap_or(Value::Null)
}

pub(crate) async fn action_allowed<U: Authenticatable>(
    user: &U,
    resource: &'static str,
    action: &'static str,
) -> laravel::Result<bool> {
    let hooks = laravel::resolve::<Hooks<U>>().await?;
    let Some(gate) = &hooks.action_gate else {
        return Ok(true);
    };

    gate(user.clone(), resource, action).await
}

fn current<'a>(teams: &'a [Team], chosen: Option<&str>) -> Option<&'a Team> {
    teams
        .iter()
        .find(|team| Some(team.id.as_str()) == chosen)
        .or_else(|| teams.first())
}

fn describe(current: Option<&Team>, teams: &[Team]) -> Value {
    let options: Vec<Value> = teams
        .iter()
        .map(|team| json!({ "id": team.id, "label": team.label }))
        .collect();
    let current = match current {
        Some(team) => json!({ "id": team.id, "label": team.label }),
        None => Value::Null,
    };

    json!({ "current": current, "options": options })
}

pub struct PanelContext<U> {
    hooks: Hooks<U>,
    before: Vec<RequestHook>,
}

impl<U> PanelContext<U> {
    pub(crate) fn new(hooks: Hooks<U>, before: Vec<RequestHook>) -> Self {
        Self { hooks, before }
    }
}

impl<U> Clone for PanelContext<U> {
    fn clone(&self) -> Self {
        Self {
            hooks: self.hooks.clone(),
            before: self.before.clone(),
        }
    }
}

impl<U: Authenticatable> laravel::http::Middleware for PanelContext<U> {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        context::add_hidden(IN_PANEL_KEY, true);
        for hook in &self.before {
            hook().await?;
        }
        let user: Option<U> = request.user().await?;
        let Some(user) = user else {
            return Ok(next.run(request).await);
        };
        context::add_hidden(USER_KEY, serde_json::to_value(user.auth_id())?);
        let Some(teams) = &self.hooks.teams else {
            return Ok(next.run(request).await);
        };

        let listed = teams(user).await?;
        let chosen: Option<String> = request.session()?.get(SESSION_KEY);
        let current = current(&listed, chosen.as_deref());
        if let Some(team) = current {
            set_team(team.id.clone());
        }
        context::add_hidden(TEAMS_KEY, describe(current, &listed));

        Ok(next.run(request).await)
    }
}

pub async fn switch<U: Authenticatable>(
    auth: Auth<U>,
    hooks: Inject<Hooks<U>>,
    session: Session,
    Json(body): Json<Map<String, Value>>,
) -> laravel::Result<Redirect> {
    let Some(teams) = &hooks.teams else {
        laravel::abort!(404);
    };
    let Some(user) = auth.user().await? else {
        laravel::abort!(403);
    };
    let chosen = match body.get("team") {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    };
    let listed = teams(user).await?;
    if !listed.iter().any(|team| team.id == chosen) {
        invalid!(team => "Choose one of your teams.");
    }
    session.put(SESSION_KEY, chosen);

    Ok(Redirect::to(crate::panel_path()))
}
