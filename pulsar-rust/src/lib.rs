mod action;
#[cfg(feature = "spatie-activitylog")]
pub mod activity;
pub mod ai;
mod breadcrumbs;
mod dashboard;
mod field;
mod filter;
mod inertia;
mod lens;
mod live;
mod login;
#[cfg(feature = "spatie-markdown")]
mod markdown;
mod mcp;
pub mod media;
mod notifications;
mod pages;
#[cfg(feature = "spatie-permission")]
pub mod permission;
mod relations;
mod resource;
pub mod schema;
mod search;
mod share;
pub mod skills;
mod sorting;
pub mod spreadsheet;
#[cfg(feature = "spatie-tags")]
pub mod tags;
mod teams;
mod tokens;
mod tool;
mod tools;
#[cfg(feature = "spatie-translatable")]
pub mod translatable;

use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use laravel::auth::{Authenticatable, Authenticate};
use laravel::config::{Config, Env, Section};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;
use laravel::http::{Next, Request, Response};
use laravel::model::{ComparableTo, Model};
use laravel::routing::RouteGroup;
use serde_json::{Map, Value};

pub use action::{Action, ActionInput};
pub use dashboard::{Bar, Dashboard, Day, Metric, Period};
pub use field::{Field, ForeignKey, SelectOption, TextValue, TimestampValue, View};
pub use filter::Filter;
pub use inertia::{PanelInertia, asset_version};
pub use lens::Lens;
pub use media::{MediaHooks, MediaItem, MediaSlot, StagedUpload};
pub use notifications::{Kind, Message, Notification, NotificationAction, PanelChannel, notify};
pub use resource::BoxFuture;
pub use resource::{
    Erased, ErasedResource, Registry, Resource, column_labels, column_values, read, update,
};
pub use share::Share;
pub use sorting::Order;
pub use spreadsheet::{Cell, Spreadsheets};
pub use teams::{
    PanelContext, Team, in_panel, panel_user_id, set_team, team_id, tool_call, tool_conversation,
};
pub use tokens::issue_token;
pub use tool::{ErasedTool, Tool, search_records, text, validate_tool_names};

pub(crate) use teams::action_allowed;

use share::{Describe, Shared};

laravel::db::migrations!(fn token_migrations = "database/migrations");

pub const NAMESPACE: &str = "panel";

#[derive(Debug, Clone, Section)]
pub struct PanelConfig {
    #[env("ADMIN_PATH", default = "/admin")]
    pub path: String,
    #[env("ADMIN_LIVE", default = true)]
    pub live: bool,
    #[env("BROADCAST_CONNECTION")]
    pub broadcast_connection: String,
    #[env("REVERB_APP_KEY")]
    pub reverb_app_key: String,
    #[env("REVERB_HOST", default = "localhost")]
    pub reverb_host: String,
    #[env("REVERB_PORT", default = 8080)]
    pub reverb_port: u16,
    #[env("REVERB_SCHEME", default = "http")]
    pub reverb_scheme: String,
}

type Check<U> = Arc<dyn Fn(&U) -> bool + Send + Sync>;
type Exclude = for<'a> fn(RouteGroup<'a>) -> RouteGroup<'a>;

pub struct PanelServiceProvider<U> {
    path: Option<String>,
    name: Option<String>,
    gate: Option<Check<U>>,
    describe: Option<Describe<U>>,
    share: Option<Share>,
    resources: Vec<Arc<dyn ErasedResource<U>>>,
    dashboards: Vec<Dashboard<U>>,
    exclude_app_inertia: Exclude,
    replaced_inertia: bool,
    teams: Option<teams::TeamsHook<U>>,
    action_gate: Option<teams::ActionGate<U>>,
    action_ran: Option<teams::ActionRan<U>>,
    markdown: Option<teams::MarkdownRenderer>,
    upload_disk: Option<String>,
    spreadsheets: Option<Spreadsheets>,
    mcp: Option<tokens::FindUser<U>>,
    tools: Vec<Arc<dyn ErasedTool<U>>>,
    tool_gate: Option<teams::ToolGate<U>>,
    ai: Option<Arc<dyn ai::Provider>>,
    ai_env: Option<AiFactory>,
    ai_resolved: std::sync::Mutex<Option<Arc<dyn ai::Provider>>>,
    permissions: Option<PermissionHooks<U>>,
    missing_replacements: Vec<&'static str>,
    registrations: Vec<Registration>,
    live: bool,
    notifications: bool,
    notification_polling: Duration,
    user: PhantomData<fn() -> U>,
}

type AiFactory = Arc<dyn Fn(&Env) -> Option<Arc<dyn ai::Provider>> + Send + Sync>;

type Registration = Arc<dyn Fn(&mut Registrar) + Send + Sync>;

type Resources<U> = [Arc<dyn ErasedResource<U>>];

struct PermissionHooks<U> {
    names: fn(&Resources<U>, &[&'static str]) -> Vec<String>,
    check: fn(&[String]) -> Result<(), String>,
    hook: fn(&Resources<U>, &[&'static str]) -> teams::RequestHook,
}

impl<U: Authenticatable> PanelServiceProvider<U> {
    pub fn new() -> Self {
        Self {
            path: None,
            name: None,
            gate: None,
            describe: None,
            share: None,
            resources: Vec::new(),
            dashboards: Vec::new(),
            exclude_app_inertia: |group| group,
            replaced_inertia: false,
            teams: None,
            action_gate: None,
            action_ran: None,
            markdown: None,
            upload_disk: None,
            spreadsheets: None,
            mcp: None,
            tools: Vec::new(),
            tool_gate: None,
            ai: None,
            ai_env: None,
            ai_resolved: std::sync::Mutex::new(None),
            permissions: None,
            missing_replacements: Vec::new(),
            registrations: Vec::new(),
            live: true,
            notifications: true,
            notification_polling: Duration::from_secs(15),
            user: PhantomData,
        }
    }

    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn gate(mut self, allows: impl Fn(&U) -> bool + Send + Sync + 'static) -> Self {
        self.gate = Some(Arc::new(allows));
        self
    }

    pub fn user(mut self, describe: impl Fn(&U) -> Value + Send + Sync + 'static) -> Self {
        self.describe = Some(Arc::new(describe));
        self
    }

    pub fn share<F>(mut self, share: F) -> Self
    where
        F: for<'a> Fn(
                &'a Request,
            ) -> Pin<
                Box<dyn Future<Output = laravel::Result<Map<String, Value>>> + Send + 'a>,
            > + Send
            + Sync
            + 'static,
    {
        self.share = Some(Arc::new(share));
        self
    }

    pub fn live(mut self, on: bool) -> Self {
        self.live = on;
        self
    }

    pub fn notifications(mut self, on: bool) -> Self {
        self.notifications = on;
        self
    }

    pub fn notification_polling(mut self, every: Duration) -> Self {
        self.notification_polling = every;
        self
    }

    pub fn resource<R: Resource<User = U>>(mut self) -> Self
    where
        u64: laravel::model::ComparableTo<<R::Model as laravel::model::Model>::Key>,
    {
        self.resources.push(Arc::new(Erased::<R>::default()));
        self
    }

    /// Registers `R` in place of the resource already registered under its key,
    /// keeping its place in the menu. A test can take an app's real panel and
    /// swap one resource for a variant this way, before or after `.permissions()`
    /// and `.activity()`. Boot fails when no resource has `R`'s key.
    ///
    /// A relation field in another resource that names the original type, such
    /// as `Field::has_many::<VehiclesResource>`, still reads through the original:
    /// replace that resource too, with a field naming `R`.
    pub fn replacing_resource<R: Resource<User = U>>(mut self) -> Self
    where
        u64: laravel::model::ComparableTo<<R::Model as laravel::model::Model>::Key>,
    {
        let replacement: Arc<dyn ErasedResource<U>> = Arc::new(Erased::<R>::default());
        match self
            .resources
            .iter()
            .position(|resource| resource.key() == R::KEY)
        {
            Some(index) => self.resources[index] = replacement,
            None => self.missing_replacements.push(R::KEY),
        }
        self
    }

    pub fn teams<F, Fut>(mut self, teams: F) -> Self
    where
        F: Fn(U) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<Vec<Team>>> + Send + 'static,
    {
        self.teams = Some(teams::teams_hook(teams));
        self
    }

    pub fn action_gate<F, Fut>(mut self, gate: F) -> Self
    where
        F: Fn(U, &'static str, &'static str) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<bool>> + Send + 'static,
    {
        self.action_gate = Some(teams::action_gate(gate));
        self
    }

    pub fn markdown_renderer<F, Fut>(mut self, render: F) -> Self
    where
        F: Fn(String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<String>> + Send + 'static,
    {
        self.markdown = Some(Arc::new(move |source| Box::pin(render(source))));

        self
    }

    pub fn mcp(mut self) -> Self
    where
        U: Model,
        u64: ComparableTo<<U as Model>::Key>,
    {
        self.mcp = Some(tokens::find_user(|id: String| async move {
            let Ok(id) = id.parse::<u64>() else {
                return Ok(None);
            };

            laravel::model::__query::<U>()
                .filter(<U as Model>::META.key.eq(id))
                .first()
                .await
        }));
        self
    }

    pub fn ai(mut self, provider: impl ai::Provider) -> Self {
        self.ai = Some(Arc::new(provider));
        self
    }

    pub fn ai_from_env(
        mut self,
        factory: impl Fn(&Env) -> Option<Arc<dyn ai::Provider>> + Send + Sync + 'static,
    ) -> Self {
        self.ai_env = Some(Arc::new(factory));
        self
    }

    pub fn tool<T: Tool<User = U>>(mut self) -> Self {
        self.tools.push(Arc::new(tool::Entry::<T>::new()));
        self
    }

    pub fn spreadsheets(mut self, spreadsheets: Spreadsheets) -> Self {
        self.spreadsheets = Some(spreadsheets);
        self
    }

    pub fn upload_disk(mut self, name: impl Into<String>) -> Self {
        self.upload_disk = Some(name.into());

        self
    }

    #[cfg(feature = "spatie-markdown")]
    pub fn markdown(self) -> Self {
        self.markdown_renderer(|source: String| async move { markdown::render(&source) })
    }

    pub fn action_ran<F, Fut>(mut self, ran: F) -> Self
    where
        F: Fn(U, &'static str, &'static str, u64) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<()>> + Send + 'static,
    {
        self.action_ran = Some(teams::chained(
            self.action_ran.take(),
            teams::action_ran(ran),
        ));
        self
    }

    #[cfg(feature = "spatie-activitylog")]
    pub fn activity<C: activity::Activity<User = U>>(mut self) -> Self
    where
        u64: laravel::model::ComparableTo<
                <<C::Users as Resource>::Model as laravel::model::Model>::Key,
            >,
    {
        self = self.resource::<activity::ActivityResource<C>>();
        let logged = teams::action_ran(
            |user: U, resource: &'static str, action: &'static str, id: u64| async move {
                let label = laravel::resolve::<Registry<U>>()
                    .await?
                    .find(resource)
                    .and_then(|found| {
                        found
                            .action_list()
                            .into_iter()
                            .find(|(key, _)| *key == action)
                    })
                    .map_or(action, |(_, label)| label);
                activity::log_action::<C>(user, resource, label, action, id).await
            },
        );
        self.action_ran = Some(teams::chained(self.action_ran.take(), logged));
        self
    }

    #[cfg(feature = "spatie-permission")]
    pub fn permissions<C: permission::Permissions<User = U>>(mut self) -> Self {
        self = self
            .resource::<permission::RolesResource<C>>()
            .resource::<permission::PermissionsResource<C>>();
        self.permissions = Some(PermissionHooks {
            names: |resources, tools| permission::Catalog::new(resources, tools).generated,
            check: |generated| permission::check(&C::config(), generated),
            hook: |resources, tools| {
                permission::hook::<C>(permission::Catalog::new(resources, tools))
            },
        });
        self.action_gate = Some(teams::action_gate(
            |user: U, resource: &'static str, action: &'static str| async move {
                permission::can::<C>(&user, &format!("run {action} on {resource}")).await
            },
        ));
        self.tool_gate = Some(teams::tool_gate(|user: U, name: &'static str| async move {
            permission::can::<C>(&user, &format!("use {name}")).await
        }));
        self.registrations.push(Arc::new(|app: &mut Registrar| {
            app.singleton(|app| async move {
                permission::registrar::<C>(
                    app.config()
                        .section::<spatie_permission::PermissionConfig>()
                        .clone(),
                )
            });
        }));
        self
    }

    pub fn permission_names(&self) -> Vec<String> {
        self.permissions
            .as_ref()
            .map(|hooks| (hooks.names)(&self.resources, &self.tool_names()))
            .unwrap_or_default()
    }

    fn tool_names(&self) -> Vec<&'static str> {
        self.tools.iter().map(|tool| tool.name()).collect()
    }

    fn before_request(&self) -> Vec<teams::RequestHook> {
        self.permissions
            .iter()
            .map(|hooks| (hooks.hook)(&self.resources, &self.tool_names()))
            .collect()
    }

    pub fn dashboard(mut self, dashboard: Dashboard<U>) -> Self {
        self.dashboards.push(dashboard);
        self
    }

    pub fn replacing_inertia<M: laravel::inertia::Middleware>(mut self) -> Self {
        self.exclude_app_inertia = |group| group.without_middleware::<M>();
        self.replaced_inertia = true;
        self
    }
}

impl<U: Authenticatable> Default for PanelServiceProvider<U> {
    fn default() -> Self {
        Self::new()
    }
}

pub fn normalize_path(path: &str) -> String {
    let trimmed = path.trim_matches('/');
    if trimmed.is_empty() {
        return "/admin".to_owned();
    }

    format!("/{trimmed}")
}

pub(crate) fn panel_path() -> String {
    normalize_path(&laravel::config().section::<PanelConfig>().path)
}

impl<U: Authenticatable> ServiceProvider for PanelServiceProvider<U> {
    fn config(&self, config: &mut Config, env: &Env) {
        if let (Some(factory), Ok(mut resolved)) = (&self.ai_env, self.ai_resolved.lock()) {
            *resolved = factory(env);
        }
        config.discover(env!("CARGO_CRATE_NAME"), env);
        if let Some(path) = &self.path {
            config.section_mut::<PanelConfig>().path = path.clone();
        }
    }

    fn register(&self, app: &mut Registrar) {
        let provider = self.ai.clone().or_else(|| {
            self.ai_resolved
                .lock()
                .ok()
                .and_then(|resolved| resolved.clone())
        });
        let path = normalize_path(&app.config().section::<PanelConfig>().path);
        let registry = Registry::new(self.resources.clone());
        let live = live::Live::new(&app.config().section::<PanelConfig>(), self.live, &path);
        let name = self.name.clone().unwrap_or_else(|| "Admin".to_owned());
        let shared = Arc::new(Shared {
            name: name.clone(),
            path: path.clone(),
            tokens: self.mcp.is_some(),
            ai: provider.is_some(),
            describe: self.describe.clone(),
            share: self.share.clone(),
            resources: registry.clone(),
            live: live.config.clone(),
            notification_poll_seconds: self
                .notifications
                .then(|| notifications::poll_seconds(self.notification_polling)),
            dashboards: self
                .dashboards
                .iter()
                .map(|dashboard| (dashboard.key, dashboard.label, dashboard.icon))
                .collect(),
        });
        let exclude = self.exclude_app_inertia;
        let hooks = teams::Hooks {
            teams: self.teams.clone(),
            action_gate: self.action_gate.clone(),
            action_ran: self.action_ran.clone(),
            tool_gate: self.tool_gate.clone(),
        };
        let before_request = self.before_request();
        let context = PanelContext::new(hooks.clone(), before_request.clone());
        let token_context = tokens::TokenContext {
            hooks: hooks.clone(),
            before: before_request,
        };
        let mcp = self.mcp.clone();
        let gate = Gate::<U> {
            allows: self.gate.clone(),
        };
        let gate_for_mcp = gate.clone();
        let endpoint_path = path.clone();
        let mcp_routes = self.mcp.is_some();
        let notification_routes = self.notifications;

        app.routing().assets(NAMESPACE, laravel::embed!("dist"));
        app.views()
            .namespace(NAMESPACE, laravel::embed!("resources/views"));
        app.discover(env!("CARGO_CRATE_NAME"));
        app.instance(registry);
        if live.on() {
            for resource in self.resources.iter().filter(|resource| resource.live()) {
                resource.listen(app.events());
            }
        }
        app.instance(live);
        app.instance(notifications::NotificationsOn(self.notifications));
        app.instance(hooks);
        app.instance(teams::Markdown(self.markdown.clone()));
        app.instance(spreadsheet::Installed(self.spreadsheets.clone()));
        app.instance(tool::CustomTools(self.tools.clone()));
        app.migrations().add(token_migrations());
        let ai_routes = provider.is_some();
        if let Some(provider) = &provider {
            app.instance(ai::Settings::<U> {
                provider: provider.clone(),
                name: name.clone(),
                describe: self.describe.clone(),
            });
        }
        app.instance(media::UploadDisk(
            self.upload_disk
                .clone()
                .unwrap_or_else(|| "local".to_owned()),
        ));
        for registration in &self.registrations {
            registration(app);
        }
        app.instance(dashboard::Dashboards::new(
            self.dashboards.clone(),
            path.clone(),
        ));
        app.routing().web(move |route| {
            exclude(route.prefix(&path))
                .middleware(context.clone())
                .middleware(laravel::inertia::middleware(PanelInertia::new(
                    shared.clone(),
                )))
                .group(|route| {
                    route.middleware(login::GuestOnly).group(|route| {
                        route.get("/login", login::create);
                    });
                    route.post("/login", login::store::<U>);
                    route.post("/logout", login::destroy::<U>);

                    route
                        .middleware(Authenticate)
                        .middleware(gate.clone())
                        .group(|route| {
                            route.post("/broadcasting/auth", live::channels::<U>());
                            route.get("/", dashboard::home::<U>);
                            route.get("/dashboards/{key}", dashboard::show::<U>);
                            route.get("/resources/{key}", pages::index::<U>);
                            route.get("/resources/{key}/new", pages::create_form::<U>);
                            route.get("/resources/{key}/lenses/{lens}", pages::lens::<U>);
                            route.get("/resources/{key}/export/{format}", spreadsheet::export::<U>);
                            route.post("/resources/{key}", pages::store::<U>);
                            route.get("/resources/{key}/{id}", pages::show::<U>);
                            route.get("/resources/{key}/{id}/edit", pages::edit_form::<U>);
                            route.put("/resources/{key}/{id}", pages::update::<U>);
                            route.delete("/resources/{key}/{id}", pages::destroy::<U>);
                            route.post("/resources/{key}/actions/{action}", pages::run_action::<U>);
                            route.post("/resources/{key}/import", spreadsheet::import::<U>);
                            route.get("/resources/{key}/{id}/media/{media}", media::show::<U>);
                            route.get(
                                "/resources/{key}/{id}/media/{media}/{conversion}",
                                media::show::<U>,
                            );
                            route.post("/uploads/{key}/{field}", media::upload::<U>);
                            route.post(
                                "/uploads/{key}/actions/{action}/{field}",
                                media::action_upload::<U>,
                            );
                            route.post("/team", teams::switch::<U>);
                            route.get("/search", search::search::<U>);
                            if notification_routes {
                                route.get("/notifications", notifications::list::<U>);
                                route.post("/notifications/read", notifications::read_all::<U>);
                                route.delete("/notifications", notifications::clear::<U>);
                                route.post("/notifications/{id}/read", notifications::read::<U>);
                                route.delete("/notifications/{id}", notifications::delete::<U>);
                            }
                            if ai_routes {
                                route.get("/ai/conversation", ai::conversation::<U>);
                                route.post("/ai/messages", ai::send::<U>);
                                route.post("/ai/conversations/{id}/confirm", ai::confirm::<U>);
                            }
                            if mcp_routes {
                                route.get("/tokens", tokens::page::<U>);
                                route.post("/tokens", tokens::create::<U>);
                                route.delete("/tokens/{id}", tokens::revoke::<U>);
                            }
                        });
                });
        });
        let Some(find) = mcp else {
            return;
        };
        app.instance(tokens::TokenGuard::<U> { find });
        app.instance(mcp::ServerName(name));
        let endpoint_gate = gate_for_mcp;
        app.routing().routes(move |route| {
            route.prefix(&endpoint_path).group(|route| {
                route.get("/mcp", mcp::method_not_allowed);
                route.delete("/mcp", mcp::method_not_allowed);
                route
                    .middleware(tokens::BearerToken)
                    .middleware(laravel::auth::Authenticate::via::<tokens::TokenGuard<U>>())
                    .middleware(token_context.clone())
                    .middleware(endpoint_gate.clone())
                    .group(|route| {
                        route.post("/mcp", mcp::endpoint::<U>);
                    });
            });
        });
    }

    async fn boot(&self, _app: &Container) -> laravel::Result<()> {
        if let Some(key) = self.missing_replacements.first() {
            return Err(laravel::Error::msg(format!(
                "panel: replacing_resource found no resource with the key {key:?} to replace"
            )));
        }
        if let Some(hooks) = &self.permissions {
            (hooks.check)(&self.permission_names()).map_err(laravel::Error::msg)?;
        }
        if !self.replaced_inertia {
            return Err(laravel::Error::msg(
                "panel: call .replacing_inertia::<HandleInertiaRequests>() on PanelServiceProvider so panel routes skip the app's Inertia middleware",
            ));
        }

        let mut keys = Vec::new();
        for resource in &self.resources {
            resource.validate().map_err(laravel::Error::msg)?;
            if keys.contains(&resource.key()) {
                return Err(laravel::Error::msg(format!(
                    "panel: two resources use the key {:?}",
                    resource.key()
                )));
            }
            keys.push(resource.key());
        }
        for resource in &self.resources {
            resource
                .check_relations(&keys)
                .map_err(laravel::Error::msg)?;
        }
        let parents: Vec<_> = self
            .resources
            .iter()
            .map(|resource| (resource.key(), resource.parent_key()))
            .collect();
        if let Some(error) = breadcrumbs::parent_loop_error(&parents) {
            return Err(laravel::Error::msg(error));
        }
        let resource_tools: Vec<String> = self
            .resources
            .iter()
            .flat_map(|resource| resource.tools())
            .map(|spec| spec.name)
            .collect();
        let resource_tools: Vec<&str> = resource_tools.iter().map(String::as_str).collect();
        let custom: Vec<&str> = self.tools.iter().map(|tool| tool.name()).collect();
        tool::validate_tool_names(&resource_tools, &custom).map_err(laravel::Error::msg)?;
        Dashboard::validate_all(&self.dashboards).map_err(laravel::Error::msg)?;

        Ok(())
    }
}

struct Gate<U> {
    allows: Option<Check<U>>,
}

impl<U> Clone for Gate<U> {
    fn clone(&self) -> Self {
        Self {
            allows: self.allows.clone(),
        }
    }
}

impl<U: Authenticatable> laravel::http::Middleware for Gate<U> {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let user: Option<U> = request.user().await?;
        let Some(user) = user else {
            laravel::abort!(403);
        };
        let allowed = match self.allows.as_ref() {
            Some(allows) => allows(&user),
            None => laravel::config().app.env.is_local(),
        };
        laravel::abort_unless(allowed, 403)?;

        Ok(next.run(request).await)
    }
}
