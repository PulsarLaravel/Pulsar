# Roles, permissions and teams

The `spatie-permission` feature adds `panel::permission`, which connects the panel to
[spatie-laravel-permission](https://crates.io/crates/spatie-laravel-permission). It's optional: a panel without it
works as before.

With it installed:

- Every resource gets four permissions: `view cars`, `create cars`, `update cars` and `delete cars`.
- Every action gets one more: `run check-in on reservations`.
- Every custom [tool](tools.md) gets `use {name}`, and needs it to run.
- Roles and Permissions resources appear in the panel.
- Actions are allowed only with their `run …` permission.
- A user's roles can be edited with a checklist field.

## Install

Turn on the feature, and add spatie-laravel-permission next to it:

```toml
[dependencies]
panel = { version = "0.0.0", features = ["spatie-permission"] }
spatie-laravel-permission = "0.1.3"
```

Describe your roles with a type that implements `Permissions`:

```rust
use panel::permission::{Config, Permissions, names};
use spatie_permission::TeamRole;

pub struct FleetPermissions;

impl Permissions for FleetPermissions {
    type User = User;
    type Role = TeamRole;

    fn config() -> Config {
        let mut fleet_manager = names::<CarsResource>();
        fleet_manager.extend(names::<DriversResource>());
        fleet_manager.extend(["view roles", "view users", "update users"].map(String::from));

        Config::new()
            .role("super-admin", Vec::<String>::new())
            .role("fleet-manager", fleet_manager)
    }
}
```

Then, in `src/app.rs`:

1. Register spatie-laravel-permission's provider before the panel.
2. Turn its teams on.
3. Call `.permissions::<C>()` after your resources and tools.

```rust
Application::configure()
    .with_config(|config, _| {
        config.section_mut::<PermissionConfig>().teams = true;
    })
    .with_providers(|providers| {
        providers.add(spatie_permission::service_provider::<User, TeamRole>());
        providers.add(
            panel::PanelServiceProvider::new()
                .replacing_inertia::<HandleInertiaRequests>()
                .resource::<CarsResource>()
                .resource::<DriversResource>()
                .resource::<UsersResource>()
                .permissions::<FleetPermissions>()
                .teams(teams)
                .gate(|_user: &User| panel::team_id().is_some()),
        );
    })
```

`.permissions::<C>()` registers the permission registrar with the super-admin check. Spatie's provider must come
first, or it replaces that registrar with its own. Add Spatie's migration as one of your own:

```rust
pub async fn migrate(tx: &mut laravel::db::AnyTransaction<'_>) -> laravel::Result<()> {
    spatie_permission::migrate(tx).await
}
```

Boot fails if the config has:

- a role without a name
- two roles with the same name
- a role that grants a permission which is neither generated nor declared with `.permission(name)`

`*` grants a role everything.

On the first panel request, the integration creates every generated and declared permission and every code role,
then syncs those roles' grants. It never deletes anything. To do the same from a seeder, call:

```rust
panel::permission::sync::<C>(&provider.permission_names()).await?;
```

`Role` must use `i64` team keys, as `TeamRole` does.

## Config

| Builder | What it does |
| --- | --- |
| `.mode(Mode::…)` | `Mode::Hybrid` (the default), `Mode::Code` or `Mode::Ui`. See below. |
| `.role(name, permissions)` | A role declared in code. |
| `.permission(name)` | An extra permission name your own code checks, such as `export cars`. |
| `.super_admin(role)` | The role that is granted everything. Defaults to `super-admin`. |
| `.system_team(team)` | The team where the super-admin role counts. Defaults to `"0"`. |
| `.guard(guard)` | The guard roles and permissions belong to. Defaults to `web`. |

### Modes

- **Hybrid:** code roles and generated permissions are locked in the panel and show as "Managed in: code". Admins
  can add their own roles and permissions next to them.
- **Code:** nothing can be created, changed or deleted in the panel. Roles and Permissions are read-only.
- **Ui:** only permissions are created from code. Code roles are ignored, and every role is made and edited in the
  panel.

## Policies

Check permissions in a resource's abilities with `permission::access::<C>` (or `permission::can::<C>` for a `bool`):

```rust
async fn view_any(user: &User) -> laravel::Result<Access> {
    panel::permission::access::<FleetPermissions>(user, "view cars").await
}
```

Permissions decide what a user may do. The resource's `scope` still decides which records they see, so keep tenant
limits there.

## Teams

`.teams(f)` lists the teams the signed-in user may work in:

```rust
pub async fn teams(user: User) -> laravel::Result<Vec<Team>>
```

- The panel keeps the chosen team in the session (`panel.team`).
- It falls back to the first team when the chosen one is no longer offered.
- It shares the team as the `team` prop, and the sidebar shows a switcher when there are two or more.
- `panel::team_id()` returns the current team in scopes, policies and metrics.
- The integration checks roles in that team.
- Outside a request, set a team with `panel::set_team(team)`.

Roles and permissions shared by every team can only be changed from the system team. In a company team, the
shared roles are listed but read-only, roles the company creates belong to that company, and permissions can't be
created, changed or deleted.

A super-admin holds their role in the system team, and is granted everything whichever team they're in. The same
role held in a company team grants nothing.

## Assigning roles

Add the roles field to your users resource:

```rust
panel::permission::roles_field::<FleetPermissions>()
```

It offers the roles visible in the current team. In the system team, those are the global roles. In a company
team, they are the global roles plus that team's own, without the super-admin role. Saving syncs the user's roles in
the current team.

Admins can't hand out more than they hold. Assigning a role, or ticking a permission on a role, that carries a
permission the editor lacks fails validation with "You can't grant permissions you don't have." The super-admin is
exempt.

## Fields used by the integration

Two field types the integration needs are available to any resource:

- `Field::checklist(label, name, options, load, save)` is a group of checkboxes stored outside the record's columns.
  Give options a group with `SelectOption::new(value, label).group(name)`.
- `.computed(read)` on a field shows a value worked out from the record. It is never written.
- `.computed_with(|user, record| async move { ... })` does the same when working it out needs the database, such as a related record. It runs once per record on each page that shows the field, so hide it from the list when it queries.

A resource's `defaults` hook fills values on create, after validation, for columns the form doesn't show.
`Field::belongs_to` also accepts an `Option<u64>` column.
