# Plan 5a: Permissions (Spatie laravel-permission)

Part of plan 5 (5a **permissions**, 5b activity log, 5c rich fields, 5d export and import).

## Intent

Admins manage who may do what in the panel itself: roles, the permissions those roles grant, and who holds which
role in which company. Pulsar builds on Spatie's official ports rather than inventing a roles system. The main
spec's "Permissions" section is the source; this document settles what that section leaves open.

## Decided by the user

- Earlier (main spec): Spatie ports; Roles and Permissions are panel resources; permissions generated per resource
  ability and per action; code, panel or hybrid management with a mode setting, hybrid by default; locked code
  rows; teams on or off; teams = Company in the demo with a company switcher; super-admin bypass; row scoping
  stays the panel's `Scope`; optional integration (Go subpackage, Rust cargo feature); the demo declares
  `super-admin` and `fleet-manager` in code and seeds a `viewer` role as if made in the panel.
- 2026-12-04: plan 5 is split 5a–5d; 5a first; "dive in", so the calls below are mine.

## Approaches considered

- **A. Generic panel features plus a thin integration (chosen).** The core packages gain features any app could
  use: a checklist field, computed fields, create defaults, a team context with a switcher, and an action gate.
  The permission integration is built from those.
- B. Hard-wire Spatie into the core. Fewer moving parts, but breaks "optional" and the plain-policy path.
- C. Dedicated role-editing pages outside the resource system. A second UI to keep in step; rejected.

## Goals

- Roles and Permissions resources in both languages, identical payloads.
- Generated permissions, synced automatically.
- Hybrid, code and panel modes, with code-managed rows locked.
- Teams with a company switcher, and a super-admin who sees every company.
- No privilege escalation through the panel: an admin can't grant what they don't hold.
- The panel still works with plain policies and no Spatie at all.

## Non-goals

- Per-tool permissions (`use <tool>`): tools arrive in plan 6, which adds them to the generated set.
- Direct (role-less) permissions on users. Spatie supports them; the panel shows and edits roles only.
- Wildcard permissions and guards other than `web`.
- A console command for syncing. Sync is automatic (see below) and exposed as a function for seeders.

## Anti-goals

- An admin who can edit roles gives themself, or anyone, a permission they don't hold.
- A company admin sees, assigns or edits another company's roles or users.
- An app without Spatie has to change anything.

## Design (my calls)

### Generic core features (both languages)

1. **Checklist field.** Component `checklist`. A multi-value field that isn't a column: the app supplies its
   options (each `{value, label, group?}`), a `load(record)` and a `save(record, values)`. Its value is an array
   of option values. Hidden from the index by default. On save, every value must be one of the options; the
   field's `save` runs after the record's own insert or update.
2. **Computed field.** Any display field may read from a function of the record instead of a column. It is
   read-only and never in forms.
3. **Create defaults.** A resource may supply column values to set on create, beyond the form (for example a
   role's guard and team).
4. **Teams.** A panel option lists the signed-in user's teams (`[{id, label}]`, ids as strings).
   - The current team lives in the session. It is re-validated on every request against the user's teams; if it
     isn't one of them, the first team applies.
   - It's set before the gate runs, and readable anywhere: Go `panel.TeamID(ctx)`, Rust `panel::team_id()`.
   - Shared prop `team`: `{current: {id, label} | null, options: [{id, label}]}`, or `null` when the panel has no
     teams option or nobody is signed in.
   - `POST {p}/team` with `{team}` switches, then redirects to the panel home (a record open in the old team may
     not exist in the new one). An id that isn't one of the user's teams is a 422 on `team`.
5. **Action gate.** A panel option checked before an action's own `can`: `(user, resource key, action key) →
   allowed`. It decides both whether an action is listed and whether it may run.

### The permission integration

- **Go:** subpackage `panel.local/panel/permission`; `permission.Install(&options, permission.Config{...})`.
- **Rust:** cargo feature `spatie-permission`, module `panel::permission`; `PanelServiceProvider::permissions(
  permission::Config::new()...)`.
- **Generated permissions**: `view <resource>`, `create <resource>`, `update <resource>`, `delete <resource>`
  for every panel resource (Roles, Permissions and the app's users resource included), and `run <action> on
  <resource>` for every action. The `on <resource>` suffix keeps two resources' same-named actions apart.
- **Sync** creates missing generated permissions and, outside `ui` mode, the code-declared roles with exactly
  their declared permissions (`*` means every generated permission). It runs once per process on the first
  panel request, and apps call it from seeders. It never deletes rows.
- **Modes:** `hybrid` (default), `code`, `ui`, as in the main spec. "Managed in code" is decided by name, against
  the generated names and (outside `ui`) the code roles; no schema change.
- **Locks.** Code-managed roles and permissions can't be updated or deleted in the panel. In `code` mode nothing
  in Roles or Permissions can be created, updated or deleted. Each row shows a `Managed in` badge, `Code` or
  `Panel`.
- **Policy helper.** `permission.Policy[M, U](key)` (Go) and `permission::can(user, name)` (Rust) check the
  generated names, through Spatie's `Can` so the super-admin hook applies. Apps combine them with their own rules.
- **Action gate** checks `run <action> on <resource>`.
- **Super-admin.** A role name, `super-admin` by default. Spatie's before hook allows everything for a user who
  holds it in the **system team**.
- **Teams, when on.**
  - Team ids are strings in the panel; Spatie's team is the panel's current team.
  - The **system team** is `"0"`: roles held there apply panel-wide, and the demo labels it "All companies".
  - Roles are global (usable in every team) or owned by one team. The Roles resource lists global roles and the
    current team's roles. A role created in the system team is global; one created in a company belongs to it.
  - The super-admin role is only listed and assignable in the system team.
- **Teams off:** no team context; roles are global; the switcher doesn't appear.
- **Roles resource** (`roles`): Name (unique), Managed in, Permissions (checklist grouped by resource, actions
  grouped with their resource).
- **Permissions resource** (`permissions`): Name (unique), Managed in.
- **Roles field** for the app's user resource: a checklist of the roles listed in the current team; saving syncs
  the user's roles in the current team only.
- **No escalation.** Unless the editor is a super-admin, saving a role's permissions or a user's roles fails
  validation if it would grant a permission the editor doesn't hold: "You can't grant permissions you don't
  have." Roles they can't fully grant are still listed, so they can see them.

### Demo

- Spatie teams on; the permission tables come from the ports' own migrations.
- The `is_admin` column goes (a new migration drops it). The factory's admin state assigns `super-admin` in the
  system team.
- Code roles: `super-admin`; `fleet-manager` with every permission on the fleet resources and their actions,
  `view roles`, `view permissions`, and `view users` and `update users`.
- Seeds: `admin@fleet.test` is super-admin; `coordinator@acme.test` is fleet-manager in Acme; a `viewer` role,
  owned by Acme and created as the panel would, holds the fleet resources' `view` permissions and is held by
  `robert@acme.test`.
- **Teams option.**
  - Super-admins see "All companies" (system team) first, then every company.
  - Everyone else sees "All companies" only if they hold a role in the system team, then the companies where they
    hold a role.
- **Gate:** the user has at least one team.
- **Scopes** use the current team. Company records filter by company, and cars and drivers through their
  location. The system team is unscoped.
- **Policies** call the permission helper, plus the existing domain rules (a car with reservations can't be
  deleted, reservations can't be created or edited, and so on).
- **Users resource** (`users`): Name, Email, Company, Title, Roles. No create or delete.

### Contract

- Field component `checklist`. Its options may carry `group`. Its value in rows and records is an array.
- Shared prop `team`.
- Route `POST {p}/team`.

### UI

- **Checklist field.**
  - Forms: grouped checkboxes with a "select all" per group.
  - Detail: the chosen labels, comma-separated, grouped.
- **Team switcher** in the header.
  - It shows the current team's name.
  - It's a select when there are two or more teams. Changing it posts to `{p}/team`.

## Left to the builder

The layout of the checkbox groups, the switcher's placement and the badge colours.
