# Plan 5b: Activity log (Spatie laravel-activitylog)

Part of plan 5 (5a permissions, **5b activity log**, 5c rich fields, 5d export and import).

## Intent

Admins can see who changed what in the panel, and when. Every write the panel makes is recorded with the admin as
the causer and the record as the subject, with field-level old and new values. The main spec's "Activity log"
section is the source. This document settles what that section leaves open.

## Decided by the user

- Main spec:
  - Use Spatie's ports: Go `github.com/spatie/laravel-activitylog-go` v0.1.2 and Rust `spatie-laravel-activitylog`
    0.2.2.
  - The admin is the causer and the record is the subject.
  - Model observers record field-level old and new values.
  - Bulk actions log explicitly.
  - Each detail page gets an Activity panel, and there is a global Activity resource.
  - Retention uses `activitylog:clean`.
  - The integration is optional: a Go subpackage and a Rust cargo feature. The demo enables it.
- 2026-12-04: "keep going" after 5a, so the calls below are mine.

## Approaches considered

- **A. Spatie's model observers plus panel context (chosen).** Each model is observed through Spatie's own observer.
  - The panel supplies the causer and a `source` property for every write made during a panel request.
  - The panel logs one extra activity per record when an action runs.
  - Writes made by the app's domain code inside an action are caught too, because they go through the same models.
- B. The panel logs its own writes explicitly. It needs no observers, but it would miss what domain functions
  change inside actions, and it would duplicate Spatie's change tracking.
- C. Audit rows in a panel-owned table. Rejected: the main spec chose Spatie.

## Design

### Reading activity: a view

Spatie stores subject and causer ids as text. The panel's relation fields work on integer ids. The integration
ships a migration that creates a view:

```sql
CREATE VIEW panel_activity AS
SELECT id, log_name, description, event,
       COALESCE(subject_type, '') AS subject_type,
       COALESCE(CAST(subject_id AS INTEGER), 0) AS subject_id,
       COALESCE(causer_type, '') AS causer_type,
       COALESCE(CAST(causer_id AS INTEGER), 0) AS causer_id,
       attribute_changes, properties, created_at
FROM activity_log
```

The read side then reuses what the panel already has, with no new UI component:

- The **Activity** resource sits over the view and is read-only.
- Its **Subject** is a `MorphTo` with one type per panel resource.
- The **Activity card** on a detail page is a `MorphMany("Activity", …, "subject")`.

### The Activity resource (key `activity`)

Fields:

| Field | What it shows |
| --- | --- |
| When | Date and time. |
| Event | Badge: `created`, `updated`, `deleted` or `run`. Filterable. |
| Description | Text. |
| Subject | `MorphTo` link. |
| Causer | `BelongsTo` the users resource, when the app names one. Filterable. |
| Changes | Computed text, for example `Mileage: 8250 → 9100; Status: available → out`. Attribute names use the subject resource's field labels where known. |

Rules:

- The resource is read-only. Create, update and delete are denied.
- `view_any` and `view` come from the integration config's `Allow` hook, which defaults to "any panel user".
  - With the permission integration, the generated `view activity` permission applies automatically.
- **Scope:** an activity is listed only when its subject is a record that the subject resource's own `Scope` would
  list, matched with one subquery per resource. A tenant never sees another company's activity.
  - Activity with no subject, or whose subject was deleted, is hidden from the scoped list. Ruling, see below.

### Writing activity

- **Causer and source.** The panel's outermost middleware marks the request as a panel request.
  - **Go:** the integration's `Spatie(config)` configure function sets `CauserResolver` to the signed-in panel user,
    and adds a `BeforeLogging` hook that writes `properties.source = "ui"` on panel requests.
  - **Rust:** the middleware runs the request inside `spatie_activitylog::with_causer`. Each observed model calls
    `panel::activity::annotate(draft)` from `before_activity_logged` to add `source`, because the Rust port has no
    global hook.
- **Model observers.** The panel derives each model's observer from its resource. It logs the resource's declared
  column fields, dirty values only on update, and never `password` or `remember_token`.
  - **Go:** `activity.Observe(resource)` returns Spatie listeners for the app's `Listeners`.
  - **Rust:** the app implements `ActivityModel` in three lines: `panel::activity::options::<R>()`, plus `annotate`.
    It registers the model with `observe::<M>(events)`. Orphan rules rule out a blanket impl.
- **Actions.** After an action runs, the panel calls a new core hook with each record:
  - Go: `Options.ActionRan`. Rust: `.action_ran(...)`.
  - The integration logs `event = "run"`, description `Ran <action label>`, and properties `{source, action}`.
  - Bulk actions log once per record.

### Core additions (generic, usable without Spatie)

- **Action hook:** `ActionRan(ctx, resource key, action key, record id)`, called inside the action's transaction.
- **Column values:** a way to read a record's declared column values.
  - Go: `ResourceDefinition.ColumnValues(record any) map[string]any`.
  - Rust: `Resource` field reads through `panel::column_values::<R>(&model)`.
- **Panel-request marker:**
  - Go: `panel.InPanel(ctx)`.
  - Rust: `panel::in_panel()`, set in `PanelContext`.
- **Rust request wrapper:** `PanelContext` gains "around" hooks that wrap the rest of the request.

### Install

- **Go:** `activity.Install[U](options, activity.Config{Users: "users"})`.
  - It appends the Activity resource and sets `ActionRan`.
  - Register Spatie with `activitylog.New(activity.Spatie[U]())`, and add `activity.Migration` to the app's
    migrations after Spatie's.
- **Rust:** `.activity::<C>()` on the provider, where `C: panel::activity::Activity` names `User` and the users
  resource. Add `panel::activity::migrate(tx)` as an app migration after Spatie's.
- **Both:** `activity::Field()` / `activity::field::<C>()` gives a resource its Activity card.

### Demo

- Both demos enable the integration.
- They observe cars, companies, drivers, locations, reservations, unavailabilities and users.
- Detail pages for cars, companies, drivers, locations and reservations get the Activity card.
- `fleet-manager` gains `view activity`.
- The fleet seeder writes with logging disabled, so a fresh demo starts with an empty log.

## Goals

- Every panel create, update, delete and action run is in the log, with the admin as causer and field changes.
- Each detail page shows its record's activity, paginated, using the same relation card as other relations.
- A global Activity list with filters, scoped so tenants only see their own records' activity.
- Identical payloads in Go and Rust.
- A panel without the integration behaves exactly as before.

## Non-goals

- `source = ai | mcp`, the tool name and the conversation id. These arrive with plan 6, which adds the values. The
  property and the hook are in place.
- Filtering by source or by log name. Each has one value until plan 6.
- Activity for writes made outside panel requests. Spatie still records them if the app observes the model, without
  a causer.
- Showing raw JSON properties.

## Rulings (mine)

- **The view.** Reading activity through a view is how the panel's integer relation fields work over Spatie's text
  ids. Non-integer subject ids become 0 and never match a resource.
  - Cost if wrong: an app with UUID keys sees no activity, but the panel only supports integer keys today anyway.
- **Hidden rows.** Subject-less and deleted-subject activity is hidden from the scoped list.
  - Cost if wrong: a deletion's own activity can't be found in the panel. The detail page is gone too, so this
    matches what the admin can still see.
- **Action logging.** Actions log `event = "run"` with the action key in `properties.action`. They don't put the key
  in `event`, so the Event filter has fixed options.
  - Cost if wrong: copy.
