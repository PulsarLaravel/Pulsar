use std::future::Future;
use std::sync::Arc;

use laravel::auth::{Auth, Authenticatable, RequestGuard};
use laravel::context;
use laravel::db::{Values, col};
use laravel::http::{HeaderValue, IntoResponse, Next, Response, StatusCode, header};
use laravel::inertia::{self, Page};
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::resource::BoxFuture;
use crate::teams::{self, Hooks, RequestHook};

const TOKEN_NAME_MAX: usize = 60;

pub(crate) type FindUser<U> =
    Arc<dyn Fn(String) -> BoxFuture<'static, laravel::Result<Option<U>>> + Send + Sync>;

pub(crate) fn find_user<U, F, Fut>(find: F) -> FindUser<U>
where
    F: Fn(String) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = laravel::Result<Option<U>>> + Send + 'static,
{
    Arc::new(move |id| Box::pin(find(id)))
}

#[model(table = "panel_tokens")]
pub(crate) struct PanelToken {
    pub id: u64,
    pub user_id: String,
    pub team_id: Option<String>,
    pub name: String,
    pub token_hash: String,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

fn hash_token(plain: &str) -> String {
    Sha256::digest(plain.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub async fn issue_token(
    user_id: &str,
    team_id: Option<&str>,
    name: &str,
) -> laravel::Result<String> {
    let digest = Sha256::digest(laravel::str::random(64).as_bytes());
    let secret: String = digest
        .iter()
        .take(20)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let plain = format!("panel_{secret}");
    let team = team_id.filter(|team| !team.is_empty()).map(str::to_owned);
    laravel::db::table("panel_tokens")
        .insert_get_id(
            Values::new()
                .set("user_id", user_id.to_owned())
                .set("team_id", team)
                .set("name", name.to_owned())
                .set("token_hash", hash_token(&plain))
                .set("created_at", laravel::now().timestamp()),
            "id",
        )
        .await?;

    Ok(plain)
}

fn token_problem(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("The name field is required.".to_owned());
    }
    if name.chars().count() > TOKEN_NAME_MAX {
        return Some("The name field must not be greater than 60 characters.".to_owned());
    }

    None
}

fn moment(timestamp: Option<Timestamp>) -> Value {
    timestamp.map_or(Value::Null, |moment| {
        json!(moment.format("%Y-%m-%dT%H:%M:%SZ"))
    })
}

pub(crate) async fn team_labels<U: Authenticatable>(user: &U) -> laravel::Result<Vec<teams::Team>> {
    let hooks = laravel::resolve::<Hooks<U>>().await?;
    let Some(teams) = &hooks.teams else {
        return Ok(Vec::new());
    };

    teams(user.clone()).await
}

pub(crate) async fn page<U: Authenticatable>(
    auth: Auth<U>,
    request: Request,
) -> laravel::Result<Page> {
    let user = crate::pages::signed_in(&auth).await?;
    let owner = crate::media::owner_of(&user);
    let tokens = PanelToken::query()
        .filter(PanelToken::user_id.eq(owner))
        .order_by(PanelToken::id.desc())
        .get()
        .await?;
    let labels = team_labels(&user).await?;
    let listed: Vec<Value> = tokens
        .iter()
        .map(|token| {
            let team = token.team_id.as_ref().map(|team| {
                labels
                    .iter()
                    .find(|each| &each.id == team)
                    .map_or_else(|| team.clone(), |each| each.label.clone())
            });
            json!({
                "id": token.id,
                "name": token.name,
                "team": team,
                "last_used_at": moment(token.last_used_at),
                "created_at": moment(Some(token.created_at)),
            })
        })
        .collect();
    let mcp_url = format!("{}{}/mcp", request.origin(), crate::panel_path());

    Ok(inertia::render(
        "Panel/Tokens",
        json!({ "tokens": listed, "mcp_url": mcp_url }),
    ))
}

pub(crate) async fn create<U: Authenticatable>(
    auth: Auth<U>,
    Json(body): Json<Map<String, Value>>,
) -> laravel::Result<Redirect> {
    let user = crate::pages::signed_in(&auth).await?;
    let name = body
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned();
    if let Some(problem) = token_problem(&name) {
        return Err(InvalidInput::new().with("name", problem).into());
    }
    let plain = issue_token(
        &crate::media::owner_of(&user),
        teams::team_id().as_deref(),
        &name,
    )
    .await?;
    inertia::flash("token", plain)?;

    Ok(Redirect::to(format!("{}/tokens", crate::panel_path())))
}

#[derive(Deserialize)]
pub(crate) struct TokenParams {
    id: String,
}

pub(crate) async fn revoke<U: Authenticatable>(
    auth: Auth<U>,
    Params(params): Params<TokenParams>,
) -> laravel::Result<Redirect> {
    let user = crate::pages::signed_in(&auth).await?;
    let Ok(id) = params.id.parse::<u64>() else {
        laravel::abort!(404);
    };
    let removed = laravel::db::table("panel_tokens")
        .filter(col("id").eq(id))
        .filter(col("user_id").eq(crate::media::owner_of(&user)))
        .delete()
        .await?;
    if removed == 0 {
        laravel::abort!(404);
    }
    inertia::flash("toast", "Revoked.")?;

    Ok(Redirect::to(format!("{}/tokens", crate::panel_path())))
}

fn unauthenticated() -> Response {
    let mut response = (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "message": "Unauthenticated." })),
    )
        .into_response();
    response
        .headers_mut()
        .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));

    response
}

#[derive(Clone)]
pub(crate) struct BearerToken;

impl laravel::http::Middleware for BearerToken {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        let plain = request.bearer_token().unwrap_or_default().trim().to_owned();
        if plain.is_empty() {
            return Ok(unauthenticated());
        }
        let Some(token) = PanelToken::query()
            .filter(PanelToken::token_hash.eq(hash_token(&plain)))
            .first()
            .await?
        else {
            return Ok(unauthenticated());
        };
        PanelToken::query()
            .filter(PanelToken::id.eq(token.id))
            .update_values(Values::new().set("last_used_at", laravel::now().timestamp()))
            .await?;
        request.extensions_mut().insert(token);

        Ok(next.run(request).await)
    }
}

pub(crate) struct TokenGuard<U> {
    pub find: FindUser<U>,
}

impl<U: Authenticatable> RequestGuard for TokenGuard<U> {
    type User = U;

    async fn user(&self, request: &Request) -> laravel::Result<Option<U>> {
        let Some(token) = request.extension::<PanelToken>() else {
            return Ok(None);
        };

        (self.find)(token.user_id.clone()).await
    }
}

pub(crate) struct TokenContext<U> {
    pub hooks: Hooks<U>,
    pub before: Vec<RequestHook>,
}

impl<U> Clone for TokenContext<U> {
    fn clone(&self) -> Self {
        Self {
            hooks: self.hooks.clone(),
            before: self.before.clone(),
        }
    }
}

impl<U: Authenticatable> laravel::http::Middleware for TokenContext<U> {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        teams::enter_panel();
        for hook in &self.before {
            hook().await?;
        }
        let user: Option<U> = request.user().await?;
        let Some(user) = user else {
            laravel::abort!(401);
        };
        context::add_hidden(teams::USER_KEY, serde_json::to_value(user.auth_id())?);
        let Some(listed_teams) = &self.hooks.teams else {
            return Ok(next.run(request).await);
        };
        let chosen = request
            .extension::<PanelToken>()
            .and_then(|token| token.team_id.clone());
        let listed = listed_teams(user).await?;
        let Some(team) = listed.iter().find(|team| Some(&team.id) == chosen.as_ref()) else {
            laravel::abort!(403);
        };
        teams::set_team(team.id.clone());
        teams::share_teams(Some(team), &listed);

        Ok(next.run(request).await)
    }
}
