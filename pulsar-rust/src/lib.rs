mod inertia;
mod resource;

use std::marker::PhantomData;
use std::sync::Arc;

use laravel::auth::{Authenticatable, Authenticate};
use laravel::config::{Config, Env, Section};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::{Next, Request, Response};
use laravel::inertia::{Page, props};
use laravel::routing::RouteGroup;
use serde_json::Value;

pub use inertia::{asset_version, render};
pub use resource::{Field, Resource, read, update};

pub const NAMESPACE: &str = "panel";

#[derive(Debug, Clone, Section)]
pub struct PanelConfig {
    #[env("ADMIN_PATH", default = "/admin")]
    pub path: String,
}

type Check<U> = Arc<dyn Fn(&U) -> bool + Send + Sync>;
type Describe<U> = Arc<dyn Fn(&U) -> Value + Send + Sync>;
type Exclude = for<'a> fn(RouteGroup<'a>) -> RouteGroup<'a>;

pub struct PanelServiceProvider<U> {
    path: Option<String>,
    gate: Option<Check<U>>,
    describe: Option<Describe<U>>,
    exclude_app_inertia: Exclude,
    user: PhantomData<fn() -> U>,
}

impl<U: Authenticatable> PanelServiceProvider<U> {
    pub fn new() -> Self {
        Self {
            path: None,
            gate: None,
            describe: None,
            exclude_app_inertia: |group| group,
            user: PhantomData,
        }
    }

    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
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

    pub fn replacing_inertia<M: laravel::inertia::Middleware>(mut self) -> Self {
        self.exclude_app_inertia = |group| group.without_middleware::<M>();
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

impl<U: Authenticatable> ServiceProvider for PanelServiceProvider<U> {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
        if let Some(path) = &self.path {
            config.section_mut::<PanelConfig>().path = path.clone();
        }
    }

    fn register(&self, app: &mut Registrar) {
        let path = normalize_path(&app.config().section::<PanelConfig>().path);
        let exclude = self.exclude_app_inertia;
        let gate = Gate::<U> {
            allows: self.gate.clone(),
            describe: self.describe.clone(),
        };

        app.routing().assets(NAMESPACE, laravel::embed!("dist"));
        app.views()
            .namespace(NAMESPACE, laravel::embed!("resources/views"));
        app.routing().web(move |route| {
            exclude(route.prefix(&path))
                .middleware(Authenticate)
                .middleware(gate.clone())
                .middleware(laravel::inertia::middleware(inertia::PanelInertia))
                .group(|route| {
                    route.get("/", hello);
                });
        });
    }
}

#[derive(Clone)]
struct PanelUser(Value);

struct Gate<U> {
    allows: Option<Check<U>>,
    describe: Option<Describe<U>>,
}

impl<U> Clone for Gate<U> {
    fn clone(&self) -> Self {
        Self {
            allows: self.allows.clone(),
            describe: self.describe.clone(),
        }
    }
}

impl<U: Authenticatable> laravel::http::Middleware for Gate<U> {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        let user: Option<U> = request.user().await?;
        let Some(user) = user else {
            laravel::abort!(403);
        };
        let allowed = self.allows.as_ref().is_some_and(|allows| allows(&user));
        laravel::abort_unless(allowed, 403)?;

        let described = self
            .describe
            .as_ref()
            .map_or(Value::Null, |describe| describe(&user));
        request.extensions_mut().insert(PanelUser(described));

        Ok(next.run(request).await)
    }
}

pub async fn hello(request: Request) -> Page {
    let user = request
        .extension::<PanelUser>()
        .map_or(Value::Null, |panel_user| panel_user.0.clone());

    render(
        "Panel/Hello",
        props! {
            message => "Admin panel is alive",
            user => user,
        },
    )
}
