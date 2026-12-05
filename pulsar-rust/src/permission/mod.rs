mod resources;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use laravel::auth::{Access, Authenticatable};
use laravel::context;
use laravel::model::Model;
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};
use spatie_permission::{GrantModel, PermissionConfig, Registrar, RoleModel, Subject};

use crate::resource::{ErasedResource, Resource};
use crate::teams::{RequestHook, team_id};

pub use resources::{PanelPermission, PanelRole, PermissionsResource, RolesResource, roles_field};

const EVERYTHING: &str = "*";

const CATALOG_KEY: &str = "panel.permission.catalog";

pub(crate) const ESCALATION: &str = "You can't grant permissions you don't have.";

const ABILITIES: [&str; 4] = ["view", "create", "update", "delete"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Hybrid,
    Code,
    Ui,
}

#[derive(Clone, Debug)]
pub struct Role {
    pub name: String,
    pub permissions: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub mode: Mode,
    pub roles: Vec<Role>,
    pub permissions: Vec<String>,
    pub super_admin: String,
    pub system_team: String,
    pub guard: String,
}

impl Default for Config {
    fn default() -> Self {
        Self::new()
    }
}

impl Config {
    pub fn new() -> Self {
        Self {
            mode: Mode::Hybrid,
            roles: Vec::new(),
            permissions: Vec::new(),
            super_admin: "super-admin".to_owned(),
            system_team: "0".to_owned(),
            guard: "web".to_owned(),
        }
    }

    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    pub fn role<I, S>(mut self, name: impl Into<String>, permissions: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.roles.push(Role {
            name: name.into(),
            permissions: permissions.into_iter().map(Into::into).collect(),
        });
        self
    }

    pub fn permission(mut self, name: impl Into<String>) -> Self {
        self.permissions.push(name.into());
        self
    }

    pub fn super_admin(mut self, role: impl Into<String>) -> Self {
        self.super_admin = role.into();
        self
    }

    pub fn system_team(mut self, team: impl Into<String>) -> Self {
        self.system_team = team.into();
        self
    }

    pub fn guard(mut self, guard: impl Into<String>) -> Self {
        self.guard = guard.into();
        self
    }

    pub(crate) fn code_role(&self, name: &str) -> bool {
        self.mode != Mode::Ui && self.roles.iter().any(|role| role.name == name)
    }
}

pub trait Permissions: Send + Sync + 'static {
    type User: Authenticatable<Id: ToString> + Model;
    type Role: RoleModel<TeamKey = i64>;

    fn config() -> Config;
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Catalog {
    pub generated: Vec<String>,
    groups: HashMap<String, String>,
    labels: HashMap<String, String>,
}

impl Catalog {
    pub(crate) fn new<U>(resources: &[Arc<dyn ErasedResource<U>>], tools: &[&'static str]) -> Self {
        let mut catalog = Self::default();
        for resource in resources {
            catalog.add(resource.key(), resource.label(), &resource.action_list());
        }
        for tool in tools {
            let name = format!("use {tool}");
            catalog.groups.insert(name.clone(), "Tools".to_owned());
            catalog.labels.insert(name.clone(), (*tool).to_owned());
            catalog.generated.push(name);
        }

        catalog
    }

    fn add(&mut self, key: &str, label: &str, actions: &[(&'static str, &'static str)]) {
        for ability in ABILITIES {
            let name = format!("{ability} {key}");
            self.groups.insert(name.clone(), label.to_owned());
            self.labels.insert(name.clone(), capitalize(ability));
            self.generated.push(name);
        }
        for (action, action_label) in actions {
            let name = format!("run {action} on {key}");
            self.groups.insert(name.clone(), label.to_owned());
            self.labels.insert(name.clone(), (*action_label).to_owned());
            self.generated.push(name);
        }
    }

    pub(crate) fn group(&self, name: &str) -> Option<&String> {
        self.groups.get(name)
    }

    pub(crate) fn label(&self, name: &str) -> Option<&String> {
        self.labels.get(name)
    }
}

fn capitalize(word: &str) -> String {
    let mut characters = word.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

pub fn names<R: Resource>() -> Vec<String> {
    let mut catalog = Catalog::default();
    let actions: Vec<(&'static str, &'static str)> = R::actions()
        .iter()
        .map(|action| (action.key, action.label))
        .collect();
    catalog.add(R::KEY, R::LABEL, &actions);

    catalog.generated
}

pub fn check(config: &Config, generated: &[String]) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for role in &config.roles {
        if role.name.trim().is_empty() {
            return Err("panel: a code role has no name".to_owned());
        }
        if seen.contains(&role.name.as_str()) {
            return Err(format!(
                "panel: two code roles use the name {:?}",
                role.name
            ));
        }
        seen.push(&role.name);
        for name in &role.permissions {
            let known =
                name == EVERYTHING || generated.contains(name) || config.permissions.contains(name);
            if !known {
                return Err(format!(
                    "panel: role {:?} grants {name:?}, which is neither generated nor declared in permissions",
                    role.name
                ));
            }
        }
    }

    Ok(())
}

fn declared(config: &Config, generated: &[String]) -> Vec<String> {
    let mut all = generated.to_vec();
    all.extend(config.permissions.iter().cloned());

    all
}

pub(crate) fn code_permission(config: &Config, catalog: &Catalog, name: &str) -> bool {
    catalog.generated.iter().any(|generated| generated == name)
        || config.permissions.iter().any(|declared| declared == name)
}

pub(crate) fn current_catalog() -> Catalog {
    context::get_hidden(CATALOG_KEY).unwrap_or_default()
}

pub(crate) fn hook<C: Permissions>(catalog: Catalog) -> RequestHook {
    let catalog = Arc::new(catalog);
    let synced = Arc::new(AtomicBool::new(false));

    Arc::new(move || {
        let catalog = catalog.clone();
        let synced = synced.clone();

        Box::pin(async move {
            context::add_hidden(CATALOG_KEY, catalog.as_ref());
            if synced.swap(true, Ordering::SeqCst) {
                return Ok(());
            }
            if let Err(error) = sync::<C>(&catalog.generated).await {
                synced.store(false, Ordering::SeqCst);
                return Err(error);
            }

            Ok(())
        })
    })
}

pub async fn sync<C: Permissions>(generated: &[String]) -> laravel::Result<()> {
    let config = C::config();
    check(&config, generated).map_err(laravel::Error::msg)?;
    let registrar = laravel::resolve::<Registrar<C::Role>>().await?;
    let declared = declared(&config, generated);
    for name in &declared {
        registrar
            .find_or_create_permission(name, &config.guard)
            .await?;
    }
    if config.mode == Mode::Ui {
        return Ok(());
    }
    for role in &config.roles {
        let found = registrar
            .find_or_create_role(&role.name, &config.guard, None)
            .await?;
        let grants = if role.permissions.iter().any(|name| name == EVERYTHING) {
            declared.clone()
        } else {
            role.permissions.clone()
        };
        registrar
            .role(&found)
            .await?
            .sync_permissions(grants)
            .await?;
    }

    Ok(())
}

pub fn registrar<C: Permissions>(config: PermissionConfig) -> laravel::Result<Registrar<C::Role>> {
    let settings = C::config();

    Ok(
        Registrar::<C::Role>::new(config)?.before(move |subject: Subject| {
            let settings = settings.clone();

            async move {
                let registrar = laravel::resolve::<Registrar<C::Role>>().await?;
                let subject = in_system_team(&registrar, &settings, subject);
                let held = registrar
                    .user(subject)?
                    .has_role(settings.super_admin.as_str())
                    .await?;

                Ok(held.then_some(true))
            }
        }),
    )
}

fn in_system_team<R: RoleModel>(
    registrar: &Registrar<R>,
    config: &Config,
    subject: Subject,
) -> Subject {
    if !registrar.config().teams {
        return subject;
    }

    subject.for_team(&config.system_team)
}

pub(crate) fn subject_for<C: Permissions>(
    registrar: &Registrar<C::Role>,
    user: &C::User,
) -> Subject {
    let subject = Subject::for_model(user, &registrar.config().default_guard);
    if !registrar.config().teams {
        return subject;
    }
    match team_id() {
        Some(team) => subject.for_team(team),
        None => subject,
    }
}

fn missing(error: &laravel::Error) -> bool {
    matches!(
        error.downcast_ref::<spatie_permission::Error>(),
        Some(spatie_permission::Error::PermissionDoesNotExist(..))
    )
}

pub async fn can<C: Permissions>(user: &C::User, name: &str) -> laravel::Result<bool> {
    let registrar = laravel::resolve::<Registrar<C::Role>>().await?;
    let subject = registrar.user(subject_for::<C>(&registrar, user))?;
    match subject.can(name).await {
        Err(error) if missing(&error) => Ok(false),
        result => result,
    }
}

pub async fn access<C: Permissions>(user: &C::User, name: &str) -> laravel::Result<Access> {
    Ok(Access::from(can::<C>(user, name).await?))
}

pub(crate) async fn super_admin<C: Permissions>(user: &C::User) -> laravel::Result<bool> {
    let config = C::config();
    let registrar = laravel::resolve::<Registrar<C::Role>>().await?;
    let subject = in_system_team(
        &registrar,
        &config,
        Subject::for_model(user, &registrar.config().default_guard),
    );

    registrar
        .user(subject)?
        .has_role(config.super_admin.as_str())
        .await
}

pub(crate) async fn check_grant<C: Permissions>(
    editor: &C::User,
    field: &str,
    wanted: &[String],
) -> laravel::Result<()> {
    if wanted.is_empty() || super_admin::<C>(editor).await? {
        return Ok(());
    }
    let registrar = laravel::resolve::<Registrar<C::Role>>().await?;
    let held: Vec<String> = registrar
        .user(subject_for::<C>(&registrar, editor))?
        .get_all_permissions()
        .await?
        .iter()
        .map(|permission| permission.grant_name().to_owned())
        .collect();
    if wanted.iter().all(|name| held.contains(name)) {
        return Ok(());
    }

    Err(InvalidInput::new().with(field, ESCALATION).into())
}
