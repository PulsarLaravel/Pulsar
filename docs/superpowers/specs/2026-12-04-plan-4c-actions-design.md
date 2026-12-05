# Plan 4c: Actions

Part of plan 4 (4a relationships, 4b filters and lenses, **4c actions**, 4d metrics and dashboards).

## Intent

Admins change records through named operations instead of raw edits: check a reservation out, check it in, cancel
it, take a car out of rotation. The same policy and validation guarantees as forms apply. The packages are the
product; the demo proves them on reservations and cars.

## Decided by the user (2026-12-04)

- **Bulk:** actions can run on many selected rows at once, but only actions marked bulk. Check-in, with an odometer
  reading, runs on one record at a time.
- **Shape (approach A):** an action is an object on the resource with optional form fields, and its run function is
  called once per record with the validated input. "We can always iterate later."

## Approaches considered

- **A. Action objects with fields, run once per record.** Chosen. Policies stay per record, partial failures are
  reported honestly, and the form renders from the field types the UI already has.
- B. A typed input struct per action. More type-safe in Go, but the UI can't render a form from it without new
  metadata, and Rust would need macros.
- C. One run per batch, as Nova does. Allows one query for many rows, but per-record policy checks and failure
  reporting become the app's job, which is where tenant mistakes creep in.

## Goals

- Declare actions on a resource in both languages with the same shape.
- Actions run from the detail page (any action) and from selected rows on the index and lens pages (bulk actions).
- Every record goes through the scope, the View policy and the action's own check before it runs.
- Validation failures, from field rules or from the app's own rules, come back as field errors for a single-record
  run, and as a per-record summary for a bulk run.
- Go and Rust payloads are identical, checked by conformance.
- The demo gains a read-only Reservations resource, its status-changing actions, and the two reservation lenses that
  4b deferred.

## Non-goals

- Queued or long-running actions with progress.
- A per-row action menu on the index. Non-bulk actions run from the detail page, one click away.
- Standalone actions that run without records.
- Creating or editing reservations through the panel form. That needs a hook for app-level validation
  (availability, opening hours), which is its own piece of work.
- Assign driver. It needs an editable nullable BelongsTo and the driver availability rule; it comes after 4c.
- Action logging. That arrives with the activity log.

## Anti-goals

- An action that runs on a record outside the user's scope, or one the user can't view. Such ids count as failures
  ("not found"), never as runs.
- A bulk run that silently drops failures. Each failed record is named in the result.
- A rule failure that half-applies. Each record's run is the app's own transaction; one record failing doesn't undo
  the others, and the result says which failed.

## Design (my calls)

### Declaring an action

Go:

```go
Actions: []panel.Action[models.Reservation, models.User]{
    {
        Key:    "check-in",
        Label:  "Check in",
        Fields: []panel.Field{panel.Number("Odometer", "odometer").Required().Min(0), ...},
        Can:    isActive,
        Run:    checkIn,
    },
    {Key: "cancel", Label: "Cancel", Bulk: true, Destructive: true, Confirm: "Cancel the selected reservations?", Can: isPending, Run: cancel},
},
```

- `Can func(ctx, as *U, record M) (bool, error)` is optional. Without it, anyone who can view the record may run
  the action.
- `Run func(ctx, as *U, record M, input panel.Input) error`. `panel.Input` has `Int(name) int64`,
  `Text(name) string`, `Date(name) date.Date` and `Value(name) any`.
- Keys follow the resource-key rules. A bad key and two actions with one key fail at boot, and so does an action
  without `Run`.

Rust: `fn actions() -> Vec<Action<Self::Model, Self::User>>`, built as
`Action::new(key, label, run).fields(vec![...]).bulk().destructive().confirm("...").can(check)`. `run` and `can` are
async functions taking the user, the record and, for `run`, an `&ActionInput` with `int`, `text` and `date`.

Action fields reuse the field constructors and their rules (Number, Text, Date, Select). They aren't model columns,
so a field name may be anything.

### Running

- Route: `POST {p}/resources/{key}/actions/{action}`. The body carries `ids` (a list) and the field values.
- Order:
  1. Unknown resource or action → 404.
  2. No ids, or more than 100 → 422 on `ids`.
  3. More than one id for a non-bulk action → 422 on `ids`: "Check in runs on one record at a time."
  4. The fields are validated once, as a form would be. Errors redirect back with Inertia `errors`.
  5. Each id, in the order given: load it through the scope (missing → "not found"), check View, then `Can`
     (refused → "not allowed"), then `Run`.
- A single-record run whose `Run` returns field errors redirects back with those errors, so the dialog shows them
  next to the fields. Any other error is a server error, as on forms.
- A bulk run collects each record's failure: its first field message, "not found" or "not allowed".
- The response redirects back to the page the action was run from, with a flashed `toast`:
  - single record, success: `Checked in.` → `"{Label}: done."`
  - bulk, all succeed: `"{Label}: 3 done."`
  - bulk, some fail: `"{Label}: 2 of 3 done. Reservation #12: A completed reservation can't make that change."`,
    naming up to three failures and then `"and 2 more"`.

### Contract

- `actions` (required) on the index, lens and detail payloads:
  `[{ key, label, bulk, destructive, confirm: string | null, fields: [field descriptors as on the form] }]`.
- Each row's `can` and the detail record's `can` gain `actions: [keys]`: the actions this user may run on that
  record.
- The action POST is documented beside the other routes.

### UI

- **Detail page:** a button per runnable action beside Edit. It opens a dialog when the action has fields or a
  confirm text, and otherwise runs straight away. The dialog renders the fields with the existing form components,
  shows errors from the server, and closes on success. Destructive actions use the destructive button style.
- **Index and lens pages:** a checkbox column, plus a "select all on this page" box, when the resource has a bulk
  action. Selecting rows shows a bar with the bulk actions that at least one selected row can run, and the selected
  count. A run posts the selected ids, then clears the selection.

### Demo

- **Reservations resource,** read-only through forms:
  - Fields: Car (BelongsTo), Starts, Ends, Status (Badge: pending, active, completed, cancelled; filterable),
    Flight number.
  - Scope: reservations of cars at the user's company's locations.
  - Lenses: "Overdue returns" (active, `ends_at` before now, earliest first) and "Upcoming airport pickups"
    (pending, with a flight number, starting within the next 48 hours, soonest first).
- **Actions on reservations:**
  - Check out: odometer, fuel (0–100), notes; only pending. Runs the existing fleet `CheckOut`.
  - Check in: odometer, fuel, notes, damage; only active. Runs `CheckIn`.
  - Cancel: bulk, destructive, confirmed; only pending. Runs `Cancel`.
- **Actions on cars:** Take out of rotation: bulk; fields From (date), Until (date) and Reason (Select:
  maintenance, cleaning, other). It creates an Unavailability for each car and rejects Until before From.

## Left to the builder

Dialog markup, the exact layout of the bulk bar, and how the action POST carries `ids` (form-encoded list or JSON
body, whichever Inertia's `router.post` sends and both backends read).
