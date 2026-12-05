# Plan 4c: Actions Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.
> Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Per-record and bulk actions with form fields in both packages, the UI and the contract, proven on
reservations and cars.

**Architecture:**
- An action is declared on the resource: key, label, fields, bulk, destructive, confirm, an optional `can` check and
  a `run` function.
- Payloads list the actions, and each record's `can.actions` lists the ones the user may run on it.
- `POST {p}/resources/{key}/actions/{action}` validates the fields once, then runs each id through the scope, View,
  `can` and `run`, and redirects back with a toast or with field errors.

**Tech Stack:** Laravel Go v0.2.0, Laravel Rust 0.2.0, React and Inertia v3, JSON Schema and ajv, conformance.

**Spec:** `docs/superpowers/specs/2026-12-04-plan-4c-actions-design.md`

## Global Constraints

- Work on `main` (solo project).
- Name the product only in docs; code uses the neutral `panel`.
- Code has no comments.
- No single-letter names, except Go's `t` and `fake`.
- Use guard clauses, and split ternaries across lines.
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Every id an action touches goes through the resource `Scope` and the View policy first.
- Go and Rust payloads, statuses, errors and toasts must be identical, and conformance compares them.

## Review Focus

1. **An id outside the scope, or unviewable, in a bulk run** (a coordinator posting a Globex reservation id).
   Expected: counted as "not found", never run, named in the toast. Tested in Tasks 3 and 5.
2. **A non-bulk action posted with several ids, no ids, or 101 ids.** Expected: a 422 on `ids`, nothing runs.
   Tested in Tasks 3 and 5.
3. **A record the action's `can` refuses** (cancelling a completed reservation in a bulk run). Expected: reported as
   "not allowed", the others still run. Tested in Tasks 3 and 5.
4. **A rule failure in a single-record run** (check-in with the odometer below check-out). Expected: a redirect back
   with `errors.odometer`, the reservation unchanged. Tested in Tasks 3 and 5.
5. **Field input of the wrong type or out of range** (`fuel=abc`, `fuel=150`, Until before From). Expected: field
   errors, nothing runs. Tested in Tasks 3 and 5.

---

### Task 1: Contract

- Files: `docs/protocol/field.schema.json` (`action` def, `can.actions` on the row and record `can`), the index,
  lens and detail schemas (required `actions`), the examples, the README (route and toast rules), the regenerated
  `pulsar-ui/src/protocol.ts`, `pulsar-ui/src/protocol.test.ts`. Both backends send `"actions": []` and
  `can.actions: []`, so live captures stay valid.
- Failing tests first:
  - The examples validate.
  - An index without `actions` is rejected.
  - An action without `fields` is rejected.
  - A row `can` without `actions` is rejected.
- Commit: `feat(contract): actions on resource payloads and per-record runnable actions`.

### Task 2: Go Reservations resource

- Demo only:
  - `admin/reservations.go` with fields Car (BelongsTo), Starts, Ends, Status (Badge, filterable) and Flight
    number.
  - Scope: cars at the company's locations.
  - Policy: ViewAny and View for admins; no Create, Update or Delete.
  - Lenses: `overdue` "Overdue returns" and `airport-pickups` "Upcoming airport pickups".
  - Navigation includes it.
- Tests (`tests/feature/panel_reservations_test.go`):
  - The coordinator sees only Acme reservations.
  - There is no create link, and `can.update` and `can.delete` are false.
  - The overdue lens lists an active reservation that ended an hour ago and not one ending tomorrow.
  - The airport pickups lens lists a pending reservation with a flight starting in 3 hours, and not one in 3 days or
    one without a flight.
  - Navigation and existing navigation-count tests are updated.
- Commit: `feat(demo): reservations in the Go panel, with overdue and airport pickup lenses`.

### Task 3: Go actions

- Package:
  - New `actions.go`: `Action[M, U]`, `Input`, validation and boot errors, `run`.
  - A shared field validator split out of `validateForm`, typing each action field by its kind.
  - Payload `actions` and `can.actions` on index, lens and detail.
  - Route `POST /resources/{key}/actions/{action}` (dispatched like the lens route if the mux refuses it).
  - Toast and error rules from the spec.
- Package tests:
  - A bad action key, a duplicate key and a missing `Run` fail at boot.
  - The toast summary names up to three failures, then "and N more".
- Demo actions:
  - Check out, Check in and Cancel on reservations.
  - Take out of rotation on cars.
- Demo tests (`tests/feature/panel_actions_test.go`):
  - `TestDetailListsRunnableActions`: pending reservation 13 lists `check-out` and `cancel` but not `check-in`, and
    the payload's `actions` describe all three with their fields.
  - `TestCheckOutRunsAndToasts`: reservation 13 becomes active; the toast is `Check out: done.`
  - `TestCheckInBelowCheckOutReadingShowsTheFieldError`: reservation 9 is active; odometer 1 redirects back with
    `errors.odometer`, and the status stays active.
  - `TestActionFieldsAreValidated`: `fuel=abc` gives a type error and `fuel=150` a max error, and nothing changes.
  - `TestBulkCancelReportsFailures`: cancelling ids 13, 14 and 9 cancels 13 and 14; the toast is
    `Cancel: 2 of 3 done. Reservation #9: not allowed.`
  - `TestBulkRunTreatsOutOfScopeIdsAsNotFound`: the coordinator cancels 13 and 16 (a Globex reservation); only 13
    is cancelled, the toast names #16 as not found, and 16 stays pending.
  - `TestNonBulkActionRefusesSeveralIds`: check-out with ids 13 and 14 gives `errors.ids`, and both stay pending.
  - `TestActionNeedsIds`: no ids gives `errors.ids`.
  - `TestUnknownActionIsNotFound`
  - `TestTakeOutOfRotationCreatesUnavailabilities`: cars 1 and 3 get unavailabilities; Until before From gives a
    field error.
- Docs and skill: an Actions section.
- Commit: `feat(pulsar-go): actions on records, one at a time or in bulk`.

### Task 4: Rust Reservations resource

- Mirrors Task 2 in `pulsar-rust-demo` (`src/admin/reservations.rs`, `tests/panel_reservations.rs`).
- Commit: `feat(demo): reservations in the Rust panel, with overdue and airport pickup lenses`.

### Task 5: Rust actions

- Mirrors Task 3:
  - `src/action.rs` with `Action::new(key, label, run)`, `.fields`, `.bulk()`, `.destructive()`, `.confirm`, `.can`
    and `ActionInput`.
  - `Resource::actions()`, the payloads, the handler and the route.
- Tests in `tests/panel_actions.rs` match Task 3's.
- Conformance must stay identical.
- Commit: `feat(pulsar-rust): actions on records, one at a time or in bulk`.

### Task 6: UI

- New `components/ActionDialog.tsx`, `components/BulkActions.tsx` and their tests. `ResourceDetail` gets action
  buttons; `ResourceList` gets selection and the bulk bar.
- Failing tests first:
  - The detail page shows `Check out` and `Cancel` and not `Check in`.
  - Check out opens a dialog with Odometer, Fuel and Notes, and submitting posts `{ids: [13], odometer, fuel, notes}`
    to `/admin/resources/reservations/actions/check-out`.
  - Server errors show under the field.
  - An action with no fields and no confirm posts straight away.
  - Destructive actions use the destructive style.
  - Index: the checkboxes appear only when a bulk action exists; selecting two rows shows "2 selected" and the bulk
    buttons.
  - Select all selects the page.
  - Running posts the selected ids.
  - A bulk action no selected row can run is hidden.
- Build, bundle test, smoke.
- Commit: `feat(pulsar-ui): action buttons, dialogs and bulk selection`.

### Task 7: Conformance and closing

- Scenarios:
  - `reservations-index`
  - `reservation-detail-actions`
  - `reservation-check-out`
  - `reservation-check-in-invalid`
  - `reservations-bulk-cancel`
  - `reservations-bulk-cancel-out-of-scope` (as the coordinator)
  - `reservation-check-out-several-ids`
  - `cars-take-out-of-rotation`
- Reinstall the demo skills.
- Run every suite, clippy, vet, fmt and smoke.
- Commit: `test(conformance): actions in both languages`.
