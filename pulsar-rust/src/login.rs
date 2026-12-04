use laravel::auth::{Auth, Authenticatable};
use laravel::hash::Password;
use laravel::http::{Next, Response};
use laravel::inertia::{Inertia, Page, render};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::session::Session;
use laravel::validation::{ValidRequest, invalid};

use crate::panel_path;

const INTENDED: &str = "url.intended";

#[derive(Clone)]
pub struct GuestOnly;

impl laravel::http::Middleware for GuestOnly {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if request.authenticated().await? {
            return Ok(Redirect::to(panel_path()).into_response());
        }

        Ok(next.run(request).await)
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    render("Panel/Login", ())
}

pub async fn store<U: Authenticatable>(
    auth: Auth<U>,
    session: Session,
    login: ValidRequest<Login>,
) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("panel-login:{}|{}", login.email, login.request().ip());

    if let Err(throttled) = rate_limit::check(&key, limit).await? {
        let seconds = throttled.retry_after().as_secs().max(1);
        invalid!(email => format!("Too many login attempts. Please try again in {seconds} seconds."));
    }

    if let Err(error) = auth
        .attempt(&login.email, &login.password)
        .remember(login.remember)
        .await
    {
        rate_limit::hit(&key, limit).await?;
        return Err(error);
    }

    rate_limit::clear(&key).await?;

    Ok(Redirect::to(intended(&session, login.request())))
}

pub async fn destroy<U: Authenticatable>(
    auth: Auth<U>,
    inertia: Inertia,
) -> laravel::Result<Redirect> {
    auth.logout().await?;

    inertia.clear_history();

    Ok(Redirect::to(format!("{}/login", panel_path())))
}

fn intended(session: &Session, request: &Request) -> String {
    let path = panel_path();
    let Some(url) = session.pull::<String>(INTENDED) else {
        return path;
    };

    let target = match url.split_once("://") {
        Some((_, rest)) => {
            let (authority, target) = rest.split_once('/').unwrap_or((rest, ""));
            let host = request.host();
            if authority.split(':').next() != Some(host.as_str()) {
                return path;
            }

            format!("/{target}")
        }
        None => url,
    };

    let page = target.split(['?', '#']).next().unwrap_or_default();
    let inside = page == path || page.starts_with(&format!("{path}/"));

    if inside { target } else { path }
}
