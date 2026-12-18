# Installing Pulsar in a Laravel Rust app

Pulsar serves the admin panel under `/admin` by default. It needs three things from your app: the provider, a
`replacing_inertia` call, and the panel's page marks discovered by the app.

## Quick start

In a new `laravel new --rust` app, this is the whole install:

```toml
# Cargo.toml (while Pulsar is unpublished)
panel = { path = "../pulsar-rust" }
```

```rust
// src/app.rs
.with_providers(|providers| {
    providers.add(panel::PanelServiceProvider::<User>::new().replacing_inertia::<HandleInertiaRequests>());
})
.with_auth(|auth, _| {
    auth.session::<model::Users<User>>();
    auth.discover("panel");
})
```

The provider is the one line of registration; `auth.discover("panel")` is a second, because Laravel Rust only lets
the app add login pages. Run `laravel migrate`, then open `/admin` and sign in with a user from your users table.
While `APP_ENV` is `local`, any signed-in user may enter; set a `gate` before you deploy (below).

## Register the provider

In `src/app.rs`, add `PanelServiceProvider` with your user type:

```rust
use laravel::prelude::*;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(
                panel::PanelServiceProvider::new()
                    .replacing_inertia::<HandleInertiaRequests>()
                    .name("Fleet")
                    .gate(|user: &User| user.is_admin)
                    .user(|user: &User| serde_json::json!({ "id": user.id, "name": user.name, "email": user.email })),
            );
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
            auth.discover("panel");
        })
}
```

- `replacing_inertia::<M>()` is required. It removes your app's Inertia middleware `M` from the panel's routes, so
  the panel shares only its own props. Boot fails with a message naming `replacing_inertia` if you leave it out.
- `auth.discover("panel")` lets Laravel find the panel's login page, so guests are redirected to `/admin/login`.
  Without it, guests get a `401`.
- `name` is the panel's display name, shared as `panel.name`. It defaults to `Admin`.
- `gate` decides who may enter the panel. Guests go to the login page; signed-in users who fail the gate get a `403`.
  Without a gate, any signed-in user may enter while `APP_ENV` is `local`, and nobody may elsewhere: set one before
  you deploy.
- `user` describes the signed-in user for the page props. It should return `id`, `name` and `email`.
- `dashboard` adds a dashboard; the first one is the home page. See [Dashboards and metrics](dashboards.md).
- `teams` lists the teams the signed-in user may switch between. See
  [Roles, permissions and teams](permissions.md#teams).
- `action_gate` decides whether the current user may run an action, on top of its `can`. The permission integration
  sets it.
- `permissions::<C>()`, behind the `spatie-permission` feature, adds roles and permissions. See
  [Roles, permissions and teams](permissions.md).
- `action_ran` runs after an action succeeds on a record, inside the action's transaction. An error rolls the action
  back.
- `markdown()`, behind the `spatie-markdown` feature, renders Markdown fields; `markdown_renderer` installs your own
  renderer. See [Markdown](markdown.md).
- `upload_disk(name)` sets the disk uploads wait on until a form is saved. It defaults to `local`. See
  [Media](media.md).
- `ai_from_env(panel::ai::anthropic::from_env)` (or `ai(provider)`) adds the assistant. See [The assistant](ai.md).
- `mcp()` serves MCP and the API tokens page; `tool::<T>()` adds a custom tool (before `permissions`). See
  [MCP](mcp.md) and [Tools](tools.md).
- `spreadsheets(...)` reads and writes CSV and Excel files for export and import; the `spatie-simple-excel` feature
  supplies `panel::spreadsheet::simple_excel()`. See [Export and import](spreadsheets.md).
- `activity::<C>()`, behind the `spatie-activitylog` feature, adds the activity log. See [Activity log](activity.md).
- `replacing_resource::<R>()` (Rust only; Go has no equivalent) swaps `R` in for the registered resource with the same
  `KEY`, keeping its place in the menu. A test can take the app's real panel and swap in a variant of one resource. It
  works before or after `permissions()` and `activity()`. Boot fails if no registered resource has `R`'s key. A relation
  field in another resource that names the original type, such as `Field::has_many::<VehiclesResource>`, still reads
  through the original, so replace that resource too, with a field naming `R`.

Set `ADMIN_PATH` in `.env` to move the panel, for example `ADMIN_PATH=backoffice`, or call `.path("backoffice")`,
which wins over the env.

## Remove the app's own login

The panel brings its own login at `/admin/login`. Delete any `/login` and `/logout` routes, handlers and login pages
your app had for the same purpose, or they will conflict with the panel's guest redirect.

## Dark mode

The theme button in the header, next to the account menu, switches between Light, Dark and System. System is the
default and follows the operating system. The choice is saved in the browser, so there is nothing to configure.

## Give your agents the skill

```sh
laravel panel:skills   # or: cargo run -- panel:skills
```

This writes the `building-pulsar-panels` skill to `.agents/skills/` and lists it in `AGENTS.md`. The skill points
agents at the guides for the installed version of Pulsar and gives them the rules for building panels. Run it again
after you upgrade.
