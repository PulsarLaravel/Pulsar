# Pulsar: an AI-forward admin panel for Laravel Go and Laravel Rust

Date: 2026-12-04
Status: approved 2026-12-04

**Pulsar** is the chosen name (2026-12-04), used in docs and folder names. The bare name is taken on crates.io and npm, so published package names are still to be decided.

**Code does not use it yet (user decision).** Packages, crates, component names, URLs, env vars and UI copy use the
neutral `panel`:
- Go package `panel`, Rust crate `panel`
- `/vendor/panel/`
- `ADMIN_PATH`
- "Admin panel"

A future rename touches folder names and one constant per package.

## Intent

Taylor Otwell said publicly that he wants a next-generation Nova for Laravel's new Go and Rust frameworks
(laravel.com/go, laravel.com/rust). It should be AI-forward, mix generative and fixed UI, and expose MCP. It
should also be free and open source. Pulsar is an attempt to build that.

Pulsar is two packages, one per language. Each works as close to Nova as makes sense. They share one React + shadcn
UI served via Inertia. A fleet-manager demo app in each language is the test bed. The goal is to **push the admin
panel to its absolute maximum** and find out what it can do. Every Pulsar feature must get a real use in the demo.

## Goals

- A developer installs Pulsar into a `laravel new --go` or `--rust` app with one dependency and one line of
  registration. They then define resources the way Nova users do.
- Nova-level admin: resources, fields, relationships, filters, actions, lenses, metrics, dashboards, search,
  policies.
- AI is a first-class feature, available in two places:
  - **An AI panel on every resource page.** It knows which resource is open, and which record on a detail page,
    and can use that resource's tools.
  - **An MCP server.** It exposes the same tools to outside agents such as Claude Code.
- A clean developer API for adding custom tools, as simple as writing a Nova action.
- Go and Rust behave the same from the UI's point of view. Each package is idiomatic in its own language.

## Non-goals (v1)

- Fully AI-generated pages. Generative UI in v1 means the AI chooses which **fixed Pulsar components** to show.
- A third-party ecosystem for custom fields, cards or tools packages.
- Customer-facing portals. The executives in the demo are data and do not log in to Pulsar.
- Support for apps outside Laravel Go and Laravel Rust, such as plain axum or plain net/http.

## Anti-goals (failure even if it works)

- Installing Pulsar requires a second process, a sidecar or Node at runtime.
- Go and Rust drift apart: the same resource definition looks or behaves differently in the UI.
- An agent, via the panel or MCP, can do something the same admin could not do by clicking. That includes
  bypassing validation or policies.
- Go users must have a Rust toolchain or cgo, or Rust users must have Go.

## Constraints (from the framework docs, Dec 2026)

- Both frameworks are **pre-1.0 beta**. Expect API churn, and pin versions in the demo apps.
- **Packages:**
  - Go: a type with `Register(app *laravel.Registrar) error`, added to `Packages: []laravel.Package{...}` in
    `bootstrap/app.go`.
  - Rust: a `ServiceProvider` (`config`, `register`, `boot`), added via `with_providers`.
  - In both, packages can register web routes, middleware, migrations, commands, views and embedded assets
    served at `/vendor/<ns>/`.
- **Inertia pages** resolve only from the app's `resources/js/pages/<Component>.tsx`. No resolver hook is
  documented. A package cannot inject pages into the app's page tree, so Pulsar must ship its own pre-built UI.
- **Models:**
  - Go: plain structs with `db`/`json` tags and generic `model.Query[T]()`. Columns are addressed by string name.
    There is no public schema API, but struct tags can be read via reflection.
  - Rust: `#[model]` structs with compile-time typed columns (`Car::vin`). There is no runtime column list and no
    string-addressed columns in the model API.
  - In both, resource fields must be **declared explicitly**, as in Nova.
- **Policies:**
  - Go: `auth.Ability[User]` functions, with no registration.
  - Rust: `#[policy]` impls with a `before` hook.
  - Pulsar must call the app's policies. It does not keep its own permission system.
- Rust packages cannot register auth guards. Pulsar uses the app's existing session guard and user model. It
  signs people in through that guard from its own login page (see Routes).

## Approaches considered

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | Each package natively implements resources, tools, the AI loop and MCP. They are held together by a written JSON contract and a shared conformance test suite run against both demo apps. | Everything is written twice. In return: one-line install, a single binary, idiomatic in each language, and the demos truly test each framework. |
| B | Thin native packages plus a shared Pulsar service, written once, that does the AI and MCP and calls back into the app. | AI logic is written once, but every app deploys a second process, and auth and policies must cross process boundaries. This breaks "easily incorporated". |
| C | One Rust core that Go calls via cgo/FFI. | Forces cgo on Go users, and types do not cross cleanly. Rejected. |

The user chose **A**.

## Decisions made with the user

- Monorepo layout:
  ```
  lap/
  ├── docs/               design docs, the JSON contract, and later Pulsar's user docs
  ├── pulsar-ui/             React + TypeScript + shadcn/ui + Inertia (React). Builds static assets.
  ├── pulsar-go/             Go package (Laravel Go)
  ├── laravel-go-test/    `laravel new --go` fleet demo using ../pulsar-go
  ├── pulsar-rust/           Rust crate (Laravel Rust)
  └── laravel-rust-test/  `laravel new --rust` fleet demo using ../pulsar-rust
  ```
- Test apps are created with the official Laravel installers, and Pulsar is "injected" into them like any third-party
  package. Go uses a `replace` directive and Rust a `path` dependency, so edits show up immediately.
- Server-driven UI: the backend sends a description of each screen, and `pulsar-ui` renders it generically, as in Nova.
- Users of Pulsar are **admins** (fleet coordinators). AI and MCP act as that admin, with that admin's permissions.
- Each resource page has its own AI panel, scoped to that resource and its tools.
- Pulsar runs an MCP server. Through it an agent can at least create drivers, vehicles and reservations.
- Built-in tools per resource (search, view, create, update, delete, run action) work with no extra code. Custom
  tools use a small typed API.
- Validation and policies run on the server for every path: form, action, AI panel and MCP.
- v1 includes metrics, dashboards and lenses (pulled forward because of the "absolute max" goal).

## Demo domain: Fleet Manager

High-end executive car service. C-suite executives borrow a car from their own company while in town for a couple
of days. They are usually collected at the airport by an optional driver and taken to the car. The car always
returns to the location it left from.

```
Company
 ├──< Location            garage/warehouse: name, address, city, timezone
 │      ├──< Car
 │      └──< Driver
 ├──< User                executive (data only; not a Pulsar admin)
 └── (Reservation)        user + car (+ optional driver), all from the same company

Unavailability            Car | Driver (polymorphic): starts_at, ends_at,
                          reason (vacation | sick | cleaning | maintenance | other), notes
```

The user rejected the name "blackout". **Unavailability** is the working name, and Downtime or Hold are acceptable
alternatives.

### Fields (each one exercises a Pulsar field type)

- **Company:** name, logo (image), primary contact, phone, website, notes (markdown).
- **Location:** name, address, city, timezone, phone, opening hours. Belongs to Company.
- **Car:**
  - At minimum (user requirement): year, make, model, VIN, license plate.
  - Plus: photos (multiple images), color (color picker), mileage (number with units), fuel type (select: gas,
    diesel, hybrid, EV), seats, features (tags: Wi-Fi, privacy glass, …), status (badge), registration document
    (file), notes (markdown).
  - Belongs to Location. Its Company is derived from the Location.
- **Driver:** name, photo, phone, email, license number, license expiry (date), languages (tags), rating, status
  badge. Belongs to Location.
- **User (executive):** name, title, email, phone, preferences (markdown). Belongs to Company. Admins are also
  Users, distinguished by `is_admin`.
- **Reservation:**
  - user, car, optional driver, starts_at, ends_at
  - status (pending → active → completed, or cancelled)
  - airport pickup: flight number and arrival time
  - check-out: time, odometer, fuel/charge level, notes
  - check-in: time, odometer, fuel/charge level, notes, damage report (text plus photos)

### Business rules (enforced server-side, used by forms, actions and tools)

- `ends_at > starts_at`.
- The car is available: no overlapping pending or active reservation, and no overlapping Unavailability.
- The driver (if any) is available on the same terms, and is based at the car's location.
- User, car and driver all belong to the same company.
- Status transitions happen only through actions:
  - Check out: pending → active.
  - Check in: active → completed. Updates the car's mileage.
  - Cancel: from pending.

### Demo Pulsar features

- **Actions:** Check out, Check in, Cancel, Assign driver, Take car out of rotation (creates an Unavailability).
- **Filters:** status, location, available between dates, fuel type, drivers unavailable this week.
- **Lenses:** Overdue returns, Upcoming airport pickups, Licenses expiring in 60 days.
- **Metrics:**
  - Value: cars out today.
  - Trend: reservations per day.
  - Partition: cars by status or by fuel type.
  - Progress: utilization per location.
- **Dashboard:** fleet overview.
- **Custom tools:**
  - `find_available_cars(city, starts_at, ends_at, needs_driver?)`. Returns options as cards that the admin
    can reserve from.
  - `take_car_out_of_rotation(vin, starts, days, reason)`. The user's canonical example.
- **Seed data:** 3 companies, 2–3 locations each, about 12 cars, about 6 drivers, and a mix of past, active and
  upcoming reservations and unavailabilities. Seeds are identical in Go and Rust, so the conformance suite can
  compare them.

## Architecture

### The contract (`docs/protocol/`)

The contract is a versioned JSON description of everything that crosses between backend and `pulsar-ui`:

- navigation
- resource index and detail payloads
- field descriptors (type, label, rules, options, visibility per screen)
- filters, actions, lenses, metrics and dashboards
- validation error shape
- AI panel messages and result blocks

It is written as JSON Schema. The TypeScript types for `pulsar-ui` are generated from it. Go and Rust each have
golden-file tests against it.

- **Timestamps (user decision, 2026-12-04).** Every timestamp is RFC 3339 in UTC with a `Z` suffix, to the second
  (`2026-12-07T09:00:00Z`). Dates without a time are `YYYY-MM-DD`. Backends format these themselves and never pass a
  database string through.
- **Conformance compares parsed JSON values**, never raw bytes, because the frameworks escape differently (for
  example, Rust writes `\/`).

### `pulsar-ui`

- A standalone Vite + React + TypeScript + shadcn/ui + `@inertiajs/react` app. It is a fixed set of generic pages
  (Dashboard, ResourceIndex, ResourceDetail, ResourceForm, Lens) plus one React component per field type.
- Builds to static assets. In dev, the monorepo build script writes the output into `pulsar-go/dist` and
  `pulsar-rust/dist`, and the release build commits that output. Go's `embed` cannot reach outside the module, so
  each package needs its own copy.
- Served by each package at `/vendor/panel/`, through `app.Assets` in Go and `routing().assets` in Rust.

### Backend packages (each, idiomatically)

- **Registration.**
  - Go: `panel.New(panel.Options{...})` goes in `Packages`.
  - Rust: `panel::PanelServiceProvider::new(...)` goes in `with_providers`. It must also be told the app's Inertia
    middleware, `.replacing_inertia::<HandleInertiaRequests>()`, so the panel's routes can drop it. The provider
    fails at boot with a message naming that call when it's missing (user decision, 2026-12-04).
  - The options take the resources, dashboards, tools, the access gate and the AI provider.
- **Routes.** Mounted under a configurable prefix (default `/admin`, set via the package options or `ADMIN_PATH`; user decision) in the web group, behind the app's session
  auth. A **gate** supplied by the app decides who can enter Pulsar. The demo uses `user.is_admin`.
- **Login (user decision, 2026-12-04).** Pulsar ships its own login page, as Nova does:
  - `GET`/`POST {prefix}/login` and `POST {prefix}/logout`.
  - A shadcn page in Pulsar's bundle.
  - Guests under the prefix go to it, whether or not the app has a login page of its own.
  - It signs people in through the app's session guard (Go: `auth.Attempt`; Rust: `Auth<User>::attempt`), so the
    session is shared with the app.
  - It throttles failed attempts.
  - A signed-in user who fails the gate gets a 403. They are not sent back to the login page.
- **Inertia.** Pulsar renders its own pages. The packages' Inertia setup must point component resolution and the
  root view at Pulsar's bundle, not the app's. See the risks section.
- **Shared props (user decision, 2026-12-04).** Panel pages don't receive the app's Inertia shared props. Pulsar
  shares its own on every page:
  - the signed-in user
  - their abilities
  - navigation
  - panel config (path, name)
  - flash
  - validation errors

  Apps add to these through a Pulsar hook (Go: an option; Rust: a provider method), not through their own Inertia
  middleware.
- **Resources.**
  - Go: `panel.Resource[models.Car]`. Fields reference columns by name, and the column names are **validated at
    startup** against the model's `db` tags via reflection, so typos fail at boot.
  - Rust: a `Resource` trait with `type Model`. Fields reference typed columns (`Car::vin`), and a derive or
    attribute macro may reduce boilerplate.
- **Policies.** Pulsar maps view, create, update, delete and run-action to the app's policies, supplied per resource.
  The same check is applied to UI routes, AI tools and MCP.
- **Migrations.** Pulsar's own tables: AI conversations and MCP tokens.

### Tools: one registry, two surfaces

The **built-in tools** for every resource are `search`, `get`, `create`, `update`, `delete`, and one tool per
action. Their input schemas are generated from the resource's fields and rules.

Custom tools are a typed input plus a handler:

```go
type TakeCarOutOfRotation struct {
    VIN    string    `json:"vin" panel:"The vehicle's VIN"`
    Starts date.Date `json:"starts"`
    Days   int       `json:"days"`
    Reason Reason    `json:"reason"`
}
func (TakeCarOutOfRotation) Description() string { return "Take a car out of rotation" }
func (t TakeCarOutOfRotation) Handle(r *web.Request) (panel.Result, error) { ... }
```

```rust
#[panel::tool(description = "Take a car out of rotation")]
pub async fn take_car_out_of_rotation(admin: &User, vin: String, starts: Date, days: u32, reason: Reason)
    -> laravel::Result<panel::Result> { ... }
```

- A tool is registered once, then appears in the AI panel of the resources it's attached to and on the MCP
  server. Tools can also be global.
- Each tool is marked **read-only** or **mutating**. In the AI panel, mutating tools return a confirmation card
  first and execute only on Confirm. Over MCP they carry MCP read-only and destructive hints, and the MCP client
  handles approval.
- A `panel.Result` is a list of **blocks** from a fixed catalog: text, resource card, resource table, metric,
  confirmation, error. That is how the generative UI works: the AI decides which blocks to show, and `pulsar-ui`
  renders them with the same components as the fixed screens.

### AI panel

- A side panel on index and detail pages, plus a global one on dashboards. Context sent to the model includes the
  resource, the current record if on a detail page, the active filters, and the admin's identity.
- The agent loop runs server-side in each package, with streaming to the UI.
- The provider sits behind an interface, and Anthropic is the default.
  - Go: official `anthropic-sdk-go`.
  - Rust: HTTP client against the Messages API, or a crate if a suitable one exists at build time.
  - Configured via env (`ADMIN_AI_PROVIDER`, `ANTHROPIC_API_KEY`, `ADMIN_AI_MODEL`).
- Conversations are stored per admin per resource.
- **Tool scope (my call).** The panel is *focused* on its resource but not limited to it:
  - Its system context lists the current resource's tools first.
  - Every tool the admin is allowed to use stays callable, so `find_available_cars` → Reserve works from the Car,
    Location or Reservation page.
  - This keeps the registry flat, with one registry and no per-resource copies. A resource only declares which
    tools it *features*.

### Permissions: Spatie laravel-permission (user decision)

Pulsar integrates with Spatie's official ports and does not build its own roles system:

| | Package | Version (Dec 2026) |
|---|---|---|
| Go | `github.com/spatie/laravel-permission-go` | v0.1.3 |
| Rust | `spatie-laravel-permission` | 0.1.2 (only SQLite tested upstream) |

Both ports use the PHP package's schema: `roles`, `permissions`, `role_has_permissions`, `model_has_roles` and
`model_has_permissions`.

- **Managed in Pulsar.** Roles and Permissions are Pulsar resources. Admins create roles, tick permissions and assign
  roles to users from the panel.
- **Generated permissions.** Pulsar generates one permission per resource ability (`view cars`, `create cars`,
  `update cars`, `delete cars`), per action (`run check-out`) and per tool (`use take_car_out_of_rotation`). The
  names are synced at boot.
  - The default resource policy checks these permissions.
  - Apps can still supply their own policy per resource. App policies can call Spatie directly:
    - Go: `permission.Can`.
    - Rust: `check_permission_to`.
- **Two ways to manage permissions, both supported (user decision).** Some teams manage roles in the panel and
  some define them in code.
  - **In code:** permissions and roles declared in code, such as the generated ones plus app-declared roles like
    `super-admin` or `fleet-manager` with their permission lists. They are synced at boot and shown in the UI
    with a **lock**: visible, assignable to users, but not editable or deletable there.
  - **In the panel:** full create, read, update and delete for everything not declared in code.
  - **A mode setting:**
    - `hybrid` (default): both of the above.
    - `code`: the UI is read-only except for assigning roles to users.
    - `ui`: nothing is synced except the generated permissions.
  - **No schema change.** "Managed in code" is decided by matching names against the in-memory code registry, not
    by adding a column. This keeps Spatie's PHP-compatible schema untouched.
  - The demo declares `super-admin` and `fleet-manager` in code and creates a `viewer` role through the UI in its
    seeds, so both paths are exercised.
- **Teams on or off.** Pulsar works with Spatie's teams mode on or off.
- **Teams = Company in the demo** (my call; the user is unsure how adopters will want this, and Pulsar supports
  both).
  - Spatie teams mode is on, and an admin's roles apply within a company.
  - Pulsar shows a **company switcher** in the header, listing the companies where the admin holds a role. It sets
    the team context per request:
    - Go: `permission.WithTeam(ctx, id)`.
    - Rust: `.for_team(id)`.
  - A **super-admin** bypasses through Spatie's app-wide `before` hook and sees all companies.
- **Row scoping.** Spatie answers "may they", not "which rows". So Pulsar adds a per-resource query scope (Nova's
  `indexQuery`/`relatableQuery` equivalent).
  - The scope applies to index, search, relationship pickers, filters, lenses, metrics, AI tools and MCP.
  - The demo scopes every resource to the current company. Cars and Drivers are scoped through their Location.
- **Optional integration.** Pulsar works with plain app policies when Spatie isn't installed.
  - Go: subpackage `pulsar-go/permission`.
  - Rust: cargo feature `spatie-permission`.
  - The demo enables it.

### Activity log: Spatie laravel-activitylog (user decision)

| | Package | Version (Dec 2026) |
|---|---|---|
| Go | `github.com/spatie/laravel-activitylog-go` | v0.1.2 |
| Rust | `spatie-laravel-activitylog` | 0.2.2 |

- Every write Pulsar performs is logged with the admin as causer and the record as subject. This covers forms,
  actions, AI tools and MCP. Properties include `source: ui | ai | mcp`, the tool name, and the AI conversation id
  where relevant.
  - The result is an audit trail of what the AI did and on whose behalf.
- Model observers log field-level old and new values. Note that bulk writes emit no model events in either port,
  so Pulsar's own bulk actions log explicitly.
- UI:
  - An **Activity** panel on every detail page, filtered by subject.
  - A global **Activity** resource, filterable by causer, source, log and event.
  - The AI can read it, which answers questions like "who took the S-Class out last week?"
- Retention uses the packages' `activitylog:clean`.
- Optional, like permissions:
  - Go: subpackage `pulsar-go/activitylog`.
  - Rust: cargo feature `spatie-activitylog`.
  - The demo enables it.

### Other Spatie ports

Spatie ported 44 packages to Go (blog, 2026-12-03) and a matching set to Rust (2026-12-01). All are 0.1-series
and pre-stable. Every package below exists in **both** languages, so parity holds.

**Pulsar integrations** (optional, same pattern as permissions):

| Package | Use in Pulsar |
|---|---|
| Media Library | backs the Image, Images (gallery) and File fields, including conversions and thumbnails |
| Tags | backs the Tags field |
| Translatable | backs a Translatable wrapper for any text field |
| Markdown | renders the Markdown field |
| Simple Excel | built-in Export and Import actions (CSV/XLSX) on every resource |

**Demo-only use:**

| Package | Use in the fleet demo |
|---|---|
| Period | availability overlap checks (reservations versus unavailability) |
| Opening Hours | Location hours; a pickup must fall within them |
| Calendar Links | "Add to calendar" on a reservation |

**Not used in v1:**
- PDF: the user decided against it for now, in both Pulsar and the demo.
- Query Builder: Pulsar's filters go through its own contract.
- Backup and Health: candidates for a later "system" dashboard.

### MCP server

- Streamable HTTP endpoint at `<prefix>/mcp` (default `/admin/mcp`).
- Authenticated by per-admin API tokens that Pulsar issues from its own UI. A tool call runs as that admin, through
  the same policies.
- Exposes the full tool registry.
- **Acting as the admin without a session (my call).** Pulsar resolves the token to the app's `User` itself and runs
  every check by passing that user **explicitly**. Both frameworks document this form:
  - Rust: `user.authorize(Policy::ability, &record)`.
  - Go: abilities are `func(ctx, *User)`, called via `auth.AuthorizeFor`.
  Pulsar does not need an auth guard, so install stays one line. Pulsar's own policy calls must therefore never read
  "the current user" implicitly, on any path. This keeps UI, AI and MCP identical. App code inside custom tools
  receives the admin as an argument for the same reason.

### Agent skills (user decision, 2026-12-04)

Any AI coding agent working in an app should be able to build Pulsar panels well. Pulsar follows the convention the
frameworks already use for their own skills (`.agents/skills/<name>/SKILL.md`, listed in the app's `AGENTS.md`):

- **Version-matched docs ship inside each package.** Pulsar's user docs live in `pulsar-go/docs/` and
  `pulsar-rust/docs/`, so the copy in the module cache always matches the installed version.
- **Each package ships a `building-pulsar-panels` skill.** It covers installing Pulsar, resources, fields,
  policies, the login and shared props, and later actions, tools and MCP. Its `scripts/docs-path` finds the
  installed package's docs (Go: `go list -m`; Rust: `cargo metadata`), and it tells the agent to read them before
  using any Pulsar API.
- **A console command installs it:** `laravel panel:skills`. The command copies the skill into
  `.agents/skills/building-pulsar-panels/` and adds one line to the Skills list in `AGENTS.md`. Running it again
  updates the skill in place and never duplicates the line.
- **Every plan that adds or changes a user-facing API updates the docs and the skill in the same task.**

### Conformance suite

This is how approach A stays honest. It lives at the root in `conformance/` (my call; it could also sit under
`pulsar-ui/`). It runs the same scenarios against both demo apps with identical seed data:

- **Contract level:** HTTP requests compared against schemas and golden payloads.
- **UI level:** Playwright flows covering create a reservation, an availability conflict, check-out and check-in,
  a lens, a metric, the AI panel confirm flow (with a stubbed model) and MCP tool calls.

A difference between Go and Rust is a failing test.

## Risks to tackle first

All four are resolved. Details, file references and the spec changes they propose are in
[the spike findings](../spikes/2026-12-04-findings.md).

1. **Serving Pulsar's own Inertia app from a package.** **Resolved:** the framework's Inertia works in both
   languages, with Pulsar's root view (`panel::app`) and its own asset version. The panel's route group drops the
   app's Inertia middleware. On Rust, the app names that middleware once at install
   (`.replacing_inertia::<HandleInertiaRequests>()`). Pulsar doesn't need its own protocol implementation.
2. **Generic CRUD on Rust's compile-time columns.** **Resolved:** each field binds a typed `Column`, and writes go
   through the model query's `update_values(Values::set(..))`. No `db::table` and no handwritten SQL. A macro only
   needs to generate a resource's name, fields, query and authorization hooks.
3. **Polymorphic relations (`MorphTo`) in both model layers.** **Resolved:** both support them natively (Go:
   `model:"morph_to"` plus `Morphs`; Rust: `#[morph]` and `#[morph_to]`), so the two-foreign-keys fallback isn't
   needed.
4. **Explicit-user authorization end to end.** **Resolved:** `auth.AuthorizeFor` (Go) and
   `user.authorize(Policy::ability, &model)` (Rust) work with no session, and Rust's `before` hook applies. MCP
   needs no token guard to authorize.

## Left to the builder

- Exact Go and Rust API naming beyond the sketches above.
- Field component styling within shadcn defaults. Dark mode is expected.
- Streaming transport for the AI panel (SSE vs the framework's broadcasting).
- Database for the demos: SQLite is suggested for zero setup.
- Order of building: suggest contract, then a Go vertical slice (Car resource end to end), then Rust parity, then
  breadth.
