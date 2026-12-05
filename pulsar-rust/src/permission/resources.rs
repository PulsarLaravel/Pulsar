use std::marker::PhantomData;

use laravel::auth::Access;
use laravel::db::{Builder, Values};
use laravel::model::{Model, model};
use serde_json::Value;
use spatie_permission::{GrantModel, PermissionKey, Registrar};

use super::{Mode, Permissions, check_grant, code_permission, current_catalog, subject_for};
use crate::field::{Field, SelectOption};
use crate::resource::Resource;
use crate::teams::team_id;

const MANAGED: [(&str, &str); 2] = [("code", "neutral"), ("panel", "info")];

const LOCKED: &str = "This is managed in code.";

const SHARED_PERMISSIONS: &str =
    "Permissions are shared by every team. Switch to the system team to change them.";

const SHARED: &str = "This role is shared by every team. Switch to the system team to change it.";

#[model(table = "roles")]
pub struct PanelRole {
    pub id: u64,
    pub name: String,
    pub guard_name: String,
}

#[model(table = "permissions")]
pub struct PanelPermission {
    pub id: u64,
    pub name: String,
    pub guard_name: String,
}

pub struct RolesResource<C>(PhantomData<fn() -> C>);

pub struct PermissionsResource<C>(PhantomData<fn() -> C>);

fn managed(code: bool) -> Value {
    if code {
        return Value::from("code");
    }

    Value::from("panel")
}

fn strings(values: Vec<String>) -> Vec<Value> {
    values.into_iter().map(Value::from).collect()
}

fn printed(values: &[Value]) -> Vec<String> {
    values
        .iter()
        .map(|value| match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
        .collect()
}

fn added(chosen: &[String], existing: &[String]) -> Vec<String> {
    chosen
        .iter()
        .filter(|name| !existing.contains(name))
        .cloned()
        .collect()
}

async fn teams_enabled<C: Permissions>() -> laravel::Result<bool> {
    Ok(laravel::resolve::<Registrar<C::Role>>()
        .await?
        .config()
        .teams)
}

fn team_key(team: &str) -> laravel::Result<i64> {
    <i64 as PermissionKey>::parse(team)
}

async fn visible_roles<C: Permissions>(
    query: Builder<PanelRole>,
) -> laravel::Result<Builder<PanelRole>> {
    if !teams_enabled::<C>().await? {
        return Ok(query);
    }
    let Some(team) = team_id() else {
        return Ok(query);
    };
    let config = C::config();
    let column = laravel::db::col("team_id");
    if team == config.system_team {
        return Ok(query.filter(column.is_null()));
    }

    Ok(query
        .filter(laravel::db::any([
            column.clone().is_null(),
            column.eq(team_key(&team)?),
        ]))
        .filter(PanelRole::name.ne(config.super_admin)))
}

async fn find_role<C: Permissions>(role: &PanelRole) -> laravel::Result<C::Role> {
    let key = <<C::Role as Model>::Key as PermissionKey>::parse(&role.id.to_string())?;

    <C::Role as GrantModel>::query()
        .filter(<C::Role as Model>::META.key.eq(key))
        .first_or_fail()
        .await
}

async fn role_grants<C: Permissions>(role: &PanelRole) -> laravel::Result<Vec<String>> {
    let registrar = laravel::resolve::<Registrar<C::Role>>().await?;
    let found = find_role::<C>(role).await?;
    let mut names: Vec<String> = registrar
        .role(&found)
        .await?
        .permissions()
        .await?
        .iter()
        .map(|permission| permission.grant_name().to_owned())
        .collect();
    names.sort();

    Ok(names)
}

async fn save_role_grants<C: Permissions>(
    editor: &C::User,
    role: &PanelRole,
    values: &[Value],
) -> laravel::Result<()> {
    let chosen = printed(values);
    let existing = role_grants::<C>(role).await?;
    check_grant::<C>(editor, "permissions", &added(&chosen, &existing)).await?;
    let registrar = laravel::resolve::<Registrar<C::Role>>().await?;
    let found = find_role::<C>(role).await?;

    registrar.role(&found).await?.sync_permissions(chosen).await
}

async fn permission_options<C: Permissions>() -> laravel::Result<Vec<SelectOption>> {
    let config = C::config();
    let names: Vec<String> = PanelPermission::query()
        .filter(PanelPermission::guard_name.eq(config.guard))
        .order_by("name")
        .get()
        .await?
        .into_iter()
        .map(|permission| permission.name)
        .collect();
    let catalog = current_catalog();

    let mut options = Vec::new();
    for name in catalog.generated.iter().filter(|name| names.contains(name)) {
        let label = catalog.label(name).cloned().unwrap_or_else(|| name.clone());
        let mut option = SelectOption::new(Value::from(name.clone()), label);
        if let Some(group) = catalog.group(name) {
            option = option.group(group.clone());
        }
        options.push(option);
    }
    for name in names
        .iter()
        .filter(|name| !catalog.generated.contains(name))
    {
        options.push(SelectOption::new(Value::from(name.clone()), name.clone()).group("Other"));
    }

    Ok(options)
}

async fn allowed<C: Permissions>(user: &C::User, name: &str) -> laravel::Result<Access> {
    super::access::<C>(user, name).await
}

async fn unless_code<C: Permissions>(user: &C::User, name: &str) -> laravel::Result<Access> {
    if C::config().mode == Mode::Code {
        return Ok(Access::deny(LOCKED));
    }

    allowed::<C>(user, name).await
}

async fn unless_locked<C: Permissions>(
    user: &C::User,
    locked: bool,
    name: &str,
) -> laravel::Result<Access> {
    if locked {
        return Ok(Access::deny(LOCKED));
    }

    unless_code::<C>(user, name).await
}

fn owning_team<C: Permissions>() -> laravel::Result<Option<i64>> {
    match team_id() {
        Some(team) if team != C::config().system_team => Ok(Some(team_key(&team)?)),
        _ => Ok(None),
    }
}

async fn shared_elsewhere<C: Permissions>(role: &PanelRole) -> laravel::Result<bool> {
    if !teams_enabled::<C>().await? {
        return Ok(false);
    }
    let owners: Vec<Option<i64>> = laravel::db::table("roles")
        .filter(laravel::db::col("id").eq(role.id))
        .pluck("team_id")
        .await?;

    Ok(owners.first().cloned().flatten() != owning_team::<C>()?)
}

async fn change_role<C: Permissions>(
    user: &C::User,
    role: &PanelRole,
    name: &str,
) -> laravel::Result<Access> {
    if shared_elsewhere::<C>(role).await? {
        return Ok(Access::deny(SHARED));
    }

    unless_locked::<C>(user, C::config().code_role(&role.name), name).await
}

impl<C: Permissions> Resource for RolesResource<C> {
    type Model = PanelRole;
    type User = C::User;

    const KEY: &'static str = "roles";
    const LABEL: &'static str = "Roles";
    const GROUP: Option<&'static str> = Some("Admin");
    const ICON: Option<&'static str> = Some("shield");
    const NAME: &'static str = "Role";

    fn fields() -> Vec<Field<PanelRole, C::User>> {
        vec![
            Field::text("Name", PanelRole::name)
                .required()
                .max(191)
                .unique()
                .searchable(),
            Field::badge_input("Managed in", "managed")
                .map(MANAGED)
                .computed(|role: &PanelRole| managed(C::config().code_role(&role.name))),
            Field::checklist(
                "Permissions",
                "permissions",
                |_user: C::User| async { permission_options::<C>().await },
                |_user: C::User, role: PanelRole| async move {
                    Ok(strings(role_grants::<C>(&role).await?))
                },
                |editor: C::User, role: PanelRole, values: Vec<Value>| async move {
                    save_role_grants::<C>(&editor, &role, &values).await
                },
            ),
        ]
    }

    fn query() -> Builder<PanelRole> {
        PanelRole::query()
    }

    fn record_id(role: &PanelRole) -> u64 {
        role.id
    }

    fn title(role: &PanelRole) -> String {
        role.name.clone()
    }

    async fn scope(
        _user: &C::User,
        query: Builder<PanelRole>,
    ) -> laravel::Result<Builder<PanelRole>> {
        visible_roles::<C>(query).await
    }

    async fn defaults(_user: &C::User, values: Values) -> laravel::Result<Values> {
        let config = C::config();
        let values = values.set("guard_name", config.guard.clone());
        if !teams_enabled::<C>().await? {
            return Ok(values);
        }
        Ok(values.set("team_id", owning_team::<C>()?))
    }

    async fn view_any(user: &C::User) -> laravel::Result<Access> {
        allowed::<C>(user, "view roles").await
    }

    async fn create(user: &C::User) -> laravel::Result<Access> {
        unless_code::<C>(user, "create roles").await
    }

    async fn view(user: &C::User, _role: &PanelRole) -> laravel::Result<Access> {
        allowed::<C>(user, "view roles").await
    }

    async fn update(user: &C::User, role: &PanelRole) -> laravel::Result<Access> {
        change_role::<C>(user, role, "update roles").await
    }

    async fn delete(user: &C::User, role: &PanelRole) -> laravel::Result<Access> {
        change_role::<C>(user, role, "delete roles").await
    }
}

async fn in_system_team<C: Permissions>(next: laravel::Result<Access>) -> laravel::Result<Access> {
    if teams_enabled::<C>().await? && owning_team::<C>()?.is_some() {
        return Ok(Access::deny(SHARED_PERMISSIONS));
    }

    next
}

fn code_managed_permission<C: Permissions>(name: &str) -> bool {
    code_permission(&C::config(), &current_catalog(), name)
}

impl<C: Permissions> Resource for PermissionsResource<C> {
    type Model = PanelPermission;
    type User = C::User;

    const KEY: &'static str = "permissions";
    const LABEL: &'static str = "Permissions";
    const GROUP: Option<&'static str> = Some("Admin");
    const ICON: Option<&'static str> = Some("key-round");
    const NAME: &'static str = "Permission";

    fn fields() -> Vec<Field<PanelPermission, C::User>> {
        vec![
            Field::text("Name", PanelPermission::name)
                .required()
                .max(191)
                .unique()
                .searchable(),
            Field::badge_input("Managed in", "managed")
                .map(MANAGED)
                .computed(|permission: &PanelPermission| {
                    managed(code_managed_permission::<C>(&permission.name))
                }),
        ]
    }

    fn query() -> Builder<PanelPermission> {
        PanelPermission::query()
    }

    fn record_id(permission: &PanelPermission) -> u64 {
        permission.id
    }

    fn title(permission: &PanelPermission) -> String {
        permission.name.clone()
    }

    async fn defaults(_user: &C::User, values: Values) -> laravel::Result<Values> {
        Ok(values.set("guard_name", C::config().guard))
    }

    async fn view_any(user: &C::User) -> laravel::Result<Access> {
        allowed::<C>(user, "view permissions").await
    }

    async fn create(user: &C::User) -> laravel::Result<Access> {
        in_system_team::<C>(unless_code::<C>(user, "create permissions").await).await
    }

    async fn view(user: &C::User, _permission: &PanelPermission) -> laravel::Result<Access> {
        allowed::<C>(user, "view permissions").await
    }

    async fn update(user: &C::User, permission: &PanelPermission) -> laravel::Result<Access> {
        let access = unless_locked::<C>(
            user,
            code_managed_permission::<C>(&permission.name),
            "update permissions",
        )
        .await;

        in_system_team::<C>(access).await
    }

    async fn delete(user: &C::User, permission: &PanelPermission) -> laravel::Result<Access> {
        let access = unless_locked::<C>(
            user,
            code_managed_permission::<C>(&permission.name),
            "delete permissions",
        )
        .await;

        in_system_team::<C>(access).await
    }
}

async fn role_options<C: Permissions>() -> laravel::Result<Vec<SelectOption>> {
    let query = PanelRole::query().filter(PanelRole::guard_name.eq(C::config().guard));

    Ok(visible_roles::<C>(query)
        .await?
        .order_by("name")
        .get()
        .await?
        .into_iter()
        .map(|role| SelectOption::new(Value::from(role.name.clone()), role.name))
        .collect())
}

async fn held_roles<C: Permissions>(record: &C::User) -> laravel::Result<Vec<String>> {
    let registrar = laravel::resolve::<Registrar<C::Role>>().await?;
    let mut names = registrar
        .user(subject_for::<C>(&registrar, record))?
        .get_role_names()
        .await?;
    names.sort();

    Ok(names)
}

async fn save_roles<C: Permissions>(
    editor: &C::User,
    record: &C::User,
    values: &[Value],
) -> laravel::Result<()> {
    let chosen = printed(values);
    let existing = held_roles::<C>(record).await?;
    let super_admin = C::config().super_admin;
    if existing.contains(&super_admin) != chosen.contains(&super_admin)
        && !super::super_admin::<C>(editor).await?
    {
        return Err(laravel::validation::InvalidInput::new()
            .with("roles", super::ESCALATION)
            .into());
    }
    let registrar = laravel::resolve::<Registrar<C::Role>>().await?;
    let team = match registrar.config().teams {
        true => team_id(),
        false => None,
    };
    let mut wanted = Vec::new();
    for name in added(&chosen, &existing) {
        let role = registrar
            .find_role(name.as_str(), &C::config().guard, team.as_deref())
            .await?;
        for permission in registrar.role(&role).await?.permissions().await? {
            wanted.push(permission.grant_name().to_owned());
        }
    }
    check_grant::<C>(editor, "roles", &wanted).await?;

    registrar
        .user(subject_for::<C>(&registrar, record))?
        .sync_roles(chosen)
        .await
}

pub fn roles_field<C: Permissions>() -> Field<C::User, C::User> {
    Field::checklist(
        "Roles",
        "roles",
        |_user: C::User| async { role_options::<C>().await },
        |_user: C::User, record: C::User| async move { Ok(strings(held_roles::<C>(&record).await?)) },
        |editor: C::User, record: C::User, values: Vec<Value>| async move {
            save_roles::<C>(&editor, &record, &values).await
        },
    )
}
