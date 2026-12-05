# Plan 5b: Activity Log Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.
> Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Spatie-backed activity logging in both panels. Every panel write is recorded with its causer and field
changes. A scoped global Activity resource and an Activity card on detail pages show it.

**Architecture:**
- Generic core hooks first: action-ran, column values, a panel-request marker and Rust around-hooks.
- A thin optional integration on top: the Go subpackage `panel/activity` and the Rust feature `spatie-activitylog`.
- Reads go through a `panel_activity` view, so the existing MorphTo and MorphMany fields render it.
- Then the demos, conformance and docs.

**Tech Stack:** Laravel Go v0.2.0 with `github.com/spatie/laravel-activitylog-go` v0.1.2; Laravel Rust 0.2.0 with
`spatie-laravel-activitylog` 0.2.2; conformance.

**Spec:** `docs/superpowers/specs/2026-12-04-plan-5b-activity-log-design.md`

## Global Constraints

- Work on `main`.
- Code uses the neutral `panel` name.
- Code has no comments.
- No single-letter names, except Go's `t` and `fake`.
- Use guard clauses, and split ternaries across lines.
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Every query goes through the resource Scope and policy.
- Go and Rust payloads are identical, and conformance compares them.
- The panel without the integration behaves exactly as before.

## Review Focus

1. **Cross-company.** The Acme coordinator's Activity list shows only activity on Acme records. Globex activity is
   hidden. Tested in Tasks 3 and 6.
2. **The causer is the admin.** An update through the panel records the signed-in user as causer, with
   `properties.source = "ui"`. Tested in Tasks 3 and 6.
3. **Field changes.** An update records only changed declared columns, old and new, and never `password`. Tested in
   Tasks 3 and 6.
4. **Rollback.** A failed validation or a checklist escalation leaves no activity, because the write rolled back.
   Tested in Tasks 3 and 6.
5. **Without the integration.** Core hooks unset means no behaviour change. Existing suites stay green.

---

### Task 1: Go core hooks

- `Options.ActionRan func(ctx context.Context, resource, action string, id any) error`.
  - Called once per record after an action's `Run` succeeds, inside the action's transaction.
  - An error rolls the action back.
- `ResourceDefinition.ColumnValues(record any) map[string]any`: the declared column fields' values, by attribute.
- `panel.InPanel(ctx) bool`, true inside panel requests. Set in `withPanelContext`.
- **Tests:**
  - ActionRan sees each record id.
  - An ActionRan error rolls the action back.
  - ColumnValues returns declared columns only.
  - InPanel is true in a panel request.
- Commit: `feat(pulsar-go): action-ran hook, column values and the panel-request marker`.

### Task 2: Go integration `panel/activity`

- `Migration`: creates and drops the `panel_activity` view from the spec.
- `Config{Users string; Allow func(ctx, user) error}`.
- `Install[U](*panel.Options, Config) error`:
  - Appends the `activity` resource and chains `ActionRan`.
  - Fails if a resource `activity` already exists, or `Users` names an unknown resource.
- `Spatie[U]() func(*activitylog.Config)`: causer resolver plus the source hook.
- `Observe[M, U](panel.Resource[M, U]) []laravel.Listener`.
- `Field() panel.Field`.
- **Tests (package):**
  - Install wiring.
  - Config errors.
  - The Changes summary formatting.
- Commit: `feat(pulsar-go): optional Spatie activity log integration`.

### Task 3: Go demo

- Register the package, the view migration and the observers.
- Add the Activity card to cars, companies, drivers, locations and reservations.
- `fleet-manager` gains `view activity`.
- The seeder writes without logging.
- **Tests (`tests/feature/panel_activity_test.go`):**
  - Update logs causer, source and dirty changes.
  - Create and delete are logged.
  - An action logs `run` per record.
  - A failed escalation logs nothing.
  - The coordinator's list is Acme-only.
  - The detail card shows the record's activity.
  - The Event filter works.
  - Activity is read-only.
- Commit: `feat(pulsar-go-demo): activity log`.

### Task 4: Rust core hooks

- `.action_ran(F)`, where `F` is `Fn(U, &'static str, &'static str, u64)`. Same semantics as Go.
- `panel::column_values::<R>(&model)`.
- `panel::in_panel()`.
- Around hooks in `PanelContext`.
- **Tests:** mirror Task 1.
- Commit: `feat(pulsar-rust): action-ran hook, column values and the panel-request marker`.

### Task 5: Rust integration (feature `spatie-activitylog`)

- `panel::activity`:
  - `Activity` trait (`User`, `USERS`, `allow`).
  - `migrate(tx)`.
  - `PanelActivity` model over the view.
  - `ActivityResource<C>`.
  - `options::<R>()` and `annotate(draft)`.
  - `field::<C>()`.
  - `.activity::<C>()` on the provider: adds the resource, the action-ran logger and the causer around-hook.
- **Tests:** mirror Task 2.
- Commit: `feat(pulsar-rust): optional Spatie activity log integration`.

### Task 6: Rust demo

- Mirrors Task 3: same observers, cards, permission and tests.
- Commit: `feat(pulsar-rust-demo): activity log`.

### Task 7: Conformance and closing

- Scenarios:
  - `activity-index`
  - `activity-index-coordinator`
  - `activity-detail`
  - `car-detail-activity` (partial `relations.activity`)
- Docs: `activity.md` in both packages, plus the installation options. Update the skills and reinstall them.
- Run every suite and smoke.
- Commit: `test(conformance): activity log in both languages`.
