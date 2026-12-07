# Activity log

The `spatie-activitylog` feature connects the panel to
[laravel-activitylog](https://crates.io/crates/spatie-laravel-activitylog). It's optional: a panel without it works as
before.

With it installed:

- Every create, update and delete made through the panel is logged with the signed-in admin as the causer and
  `source: "ui"` in its properties (`mcp` or `ai`, plus the tool's name, when an agent made the change). Only the
  fields the resource declares are logged, never passwords or remember tokens, and only the ones that changed.
  An update that changes none of them isn't logged.
- Every action logs one `run` entry per record it ran on, with the action's key in its properties.
- An Activity resource lists the log, newest first. It's read-only, filters by event and causer, and shows a
  readable summary of each change, such as `Mileage: 8250 → 99001`.
- A record's detail page can show its own activity as a card.
- Admins see only activity on records their resources' `scope` lets them see.

Writes that fail validation or authorization, and actions whose transaction rolls back, leave no activity.

## Install

Turn on the feature and add laravel-activitylog:

```toml
panel = { version = "...", features = ["spatie-activitylog"] }
spatie-laravel-activitylog = "0.2.2"
```

Describe the log with a type that implements `panel::activity::Activity`:

```rust
use panel::activity::{Activity, Subject, subject};

pub struct FleetActivity;

impl Activity for FleetActivity {
    type User = User;
    type Users = UsersResource;

    fn subjects() -> Vec<Subject<User>> {
        vec![subject::<CarsResource>(), subject::<DriversResource>()]
    }

    async fn allow(user: &User) -> laravel::Result<Access> {
        panel::permission::access::<FleetPermissions>(user, "view activity").await
    }
}
```

- `Users` is the resource that lists your users. The Causer column links to it.
- `subjects` lists every resource whose activity the log should show. An entry about any other model is hidden.
- `allow` decides who may open the Activity resource. Leave it out to let every admin in.

Each logged model implements `ActivityModel` with the panel's options and annotation:

```rust
use panel::activity::{annotate, options};
use spatie_activitylog::{ActivityDraft, ActivityModel, LogOptions};

impl ActivityModel for Car {
    fn get_activitylog_options(&self) -> LogOptions {
        options::<CarsResource>()
    }

    fn before_activity_logged(&self, draft: &mut ActivityDraft, _event: &str) -> spatie_activitylog::Result<()> {
        annotate::<FleetActivity>(draft);
        Ok(())
    }
}
```

Then register the provider, observe the models, and call `activity::<C>()` after your resources, which it reads for
action labels, and before `permissions::<C>()`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(spatie_activitylog::service_provider());
        providers.add(
            panel::PanelServiceProvider::new()
                .resource::<CarsResource>()
                .activity::<FleetActivity>()
                .permissions::<FleetPermissions>(),
        );
    })
    .with_events(|events, _| {
        spatie_activitylog::observe::<Car>(events);
    })
```

Add a migration that calls `panel::activity::migrate(tx)` after laravel-activitylog's own. It creates the
`panel_activity` view the resource reads from.

Seeders that run with `#[seeder(without_events)]` leave the log empty.

## Activity on a detail page

Add `panel::activity::field::<FleetActivity, Car>()` to a resource's fields to show that record's activity as a card.
The card loads after the page, like any other relation.

## Permissions

With the permission integration, the Activity resource brings a `view activity` permission. Grant it to the roles
that should read the log. There are no create, update or delete permissions to grant: nobody can change the log
through the panel.
