# Plan 5a: Permissions Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.
> Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Spatie-backed roles and permissions in both panels: Roles and Permissions resources, generated
permissions, the three management modes, teams with a company switcher, super-admin, and no escalation.

**Architecture:**
- Generic core features first: checklist field, computed fields, create defaults, a team context and an action
  gate.
- A thin optional integration on top: the Go subpackage `panel/permission` and the Rust feature
  `spatie-permission`.
- Then the demos.

**Tech Stack:** Laravel Go v0.2.0 with `github.com/spatie/laravel-permission-go` v0.1.3; Laravel Rust 0.2.0 with
`spatie-laravel-permission` 0.1.3; React and Inertia v3; JSON Schema and ajv; conformance.

**Spec:** `docs/superpowers/specs/2026-12-04-plan-5a-permissions-design.md`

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

1. **Escalation.** A fleet-manager ticks a permission they lack on the viewer role, or assigns a role carrying one
   → 422 with "You can't grant permissions you don't have." Tested in Tasks 4 and 7.
2. **Cross-company.**
   - The coordinator lists users and roles and sees only Acme's users and global and Acme roles.
   - Posting another company's id to `{p}/team` gives a 422.
   - Tested in Tasks 2, 4, 5 and 7.
3. **Locked rows.** Updating or deleting a code role, or a generated permission, gives a 403. In `code` mode,
   creating a role gives a 403. Tested in Tasks 3 and 6.
4. **Super-admin scope.**
   - The super-admin role isn't offered outside the system team.
   - A super-admin role assigned in a company grants nothing extra.
   - Tested in Tasks 4 and 7.
5. **A stale session team** (the role was removed): the next request falls back to the first team, or 403s via
   the gate when there's none. Tested in Tasks 2 and 5.

---

### Task 1: Contract

- `field.schema.json`:
  - Component enum gains `checklist`.
  - Options may carry a `group` string.
  - Row and record values may be arrays of strings or integers.
- `shared.schema.json`: `team`, either `null` or `{current: {id, label} | null, options: [{id, label}]}`. It's
  optional in `required`, so captures stay valid until the backends send it; Task 9 makes it required.
- Examples: a `Panel-ResourceForm` variant with a checklist field (`examples/Panel-ResourceForm-role.json`), and a
  `team` on `Panel-Dashboard.json`.
- README:
  - The `POST {p}/team` route.
  - The checklist rules.
  - The team rules.
- Regenerate types. Protocol tests:
  - The role form example validates.
  - A checklist value that isn't an array is rejected.
  - A team option without a label is rejected.
- Commit: `feat(contract): checklist fields and teams`.

### Task 2: Go core

Package-only, no Spatie.

- **Fields:**
  - `panel.Checklist[M any](label, name string, options func(ctx) ([]Option, error), load func(ctx, M) ([]any,
    error), save func(ctx, M, []any) error) Field`.
  - `Option` gains `Group string`.
  - `panel.Computed[M any](field Field, read func(M) any) Field`.
- **Resource and options:**
  - `Resource.Defaults func(ctx, as *U) (map[string]any, error)`.
  - `Options.Teams func(ctx) ([]panel.Team, error)` with `Team{ID, Label string}`.
  - `panel.TeamID(ctx) string`.
  - `Options.ActionGate func(ctx, resource, action string) (bool, error)`.
- **Pages:**
  - Checklist values are read in detail and form, validated against the options, and saved after insert or update.
  - Computed values are read in index and detail.
  - Team middleware runs before the gate.
  - The shared `team` prop.
  - `POST /team`.
- **Tests** (package tests over a test resource and a demo-free panel where possible; otherwise demo tests in
  Task 4):
  - Checklist validation rejects an unknown value.
  - Computed values appear on the index and aren't editable.
  - Defaults are applied on create.
  - A team outside the options gives a 422.
  - A stale session team falls back to the first.
  - The action gate hides and blocks an action.
- Commit: `feat(pulsar-go): checklist and computed fields, create defaults, teams and an action gate`.

### Task 3: Go permission integration

- `pulsar-go/permission`:
  - `Config{Mode, Roles []Role{Name, Permissions []string}, SuperAdmin string, Teams bool, SystemTeam string}`
  - `Install(*panel.Options, Config)`: adds the Roles and Permissions resources and the action gate, and
    wraps the first request with Sync.
  - `Sync(ctx, options)`.
  - `Policy[M, U](key)`.
  - `Can(ctx, user, name)`.
  - `RolesField[U]()`.
  - `Spatie(config Config) func(*spatie.Config)`: sets the before hook and the team resolver.
- **Tests:**
  - Generated names for resources and actions.
  - Locked rows are denied.
  - `code` mode denies create.
  - Sync is idempotent and never deletes.
  - Escalation validation.
- Commit: `feat(pulsar-go): optional Spatie permission integration`.

### Task 4: Go demo

- Add the Spatie package and the migrations (teams on), and drop `is_admin`.
- The factory's admin state assigns `super-admin` in team `"0"`.
- Seeds:
  - Sync the permissions.
  - Assign the super-admin and fleet-manager roles.
  - Create the Acme viewer role with view permissions and assign it to robert@acme.test.
- Teams option, gate, scopes on `TeamID`, and policies via `permission.Can`.
- Users resource with the Roles field. Install with the code roles.
- **Tests** (`tests/feature/panel_permissions_test.go`):
  - The super-admin sees the Roles and Permissions resources, and every company in the switcher.
  - The coordinator's switcher offers only Acme.
  - The viewer can view cars but can't create them.
  - The viewer's Cars index shows no edit or delete.
  - A locked role's update is a 403.
  - The escalation is a 422.
  - Users are scoped to the company.
  - Switching to the system team as coordinator is a 422.
  - The super-admin role isn't offered in Acme.
  - Existing panel tests stay green (the admin state now means super-admin).
- Commit: `feat(pulsar-go-demo): roles, permissions and company teams`.

### Task 5: Rust core

- Mirrors Task 2:
  - `Field::checklist`.
  - `.computed(...)`.
  - `SelectOption.group`.
  - `Resource::defaults`.
  - `PanelServiceProvider::teams(...)`.
  - `panel::team_id()` (from `laravel::context`).
  - `.action_gate(...)`.
  - The team middleware, shared prop and `POST /team`.
- Tests mirror Task 2.
- Commit: `feat(pulsar-rust): checklist and computed fields, create defaults, teams and an action gate`.

### Task 6: Rust permission integration

- Mirrors Task 3 behind the cargo feature `spatie-permission`, as module `panel::permission`:
  - `Config`.
  - `PanelServiceProvider::permissions(Config)`.
  - `sync`.
  - `can`.
  - `roles_field`.
  - The registrar's before hook.
- Tests mirror Task 3.
- Commit: `feat(pulsar-rust): optional Spatie permission integration`.

### Task 7: Rust demo

- Mirrors Task 4: same roles, seeds, users resource and tests.
- Commit: `feat(pulsar-rust-demo): roles, permissions and company teams`.

### Task 8: UI

- Checklist field:
  - The form has grouped checkboxes with a select-all per group, and posts an array.
  - The detail lists labels by group.
- Team switcher in `PanelLayout`:
  - It shows the current name.
  - With 2+ teams it's a select that posts `{team}` to `{p}/team`.
- **Tests:**
  - Grouped checkboxes are ticked from the value.
  - Select-all ticks a group.
  - The submitted array.
  - The detail labels.
  - The switcher is absent without a team.
  - One team shows its name and no select.
  - With two, changing it posts.
- Build and bundle sync.
- Commit: `feat(pulsar-ui): checklist fields and the team switcher`.

### Task 9: Conformance and closing

- `team` becomes required in `shared.schema.json`.
- Scenarios:
  - `roles-index`
  - `role-detail`
  - `role-form`
  - `permissions-index`
  - `users-index-coordinator`
  - `team-switch-invalid`
  - `viewer-cars-index`
- Existing captures stay identical across languages.
- Docs (`permissions.md` in both packages, plus the installation options) and the skills, reinstalled.
- Run every suite and smoke.
- Commit: `test(conformance): permissions and teams in both languages`.
