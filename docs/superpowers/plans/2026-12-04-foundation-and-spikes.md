# Pulsar Plan 1: Foundation, Fleet Domain and Spikes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Stand up the monorepo and both fleet demo apps with the full domain, business rules and seeds. Then run
the four de-risking spikes from the spec, so later plans build on proven ground.

**Architecture:**
- The two official Laravel apps (`laravel-go-test`, `laravel-rust-test`) hold the fleet domain natively.
- `pulsar-ui` is a minimal standalone Inertia/React bundle.
- `pulsar-go` and `pulsar-rust` start as minimal packages. They prove four things:
  1. They can mount `/admin` and serve Pulsar's own Inertia pages.
  2. They can do generic field read/write on the app's models.
  3. They can authorize with an explicitly passed user and no session.
  4. The Unavailability polymorphic relation works in both model layers. This is covered by the domain tasks.

**Tech Stack:**
- Laravel Go (`go.laravel.com`, Go 1.27.4 installed)
- Laravel Rust (`laravel-rust` crate, rustc 1.100.1 installed)
- SQLite
- Node 26 / npm 11, Vite, React, TypeScript, shadcn/ui, `@inertiajs/react` ^3.11, Vitest

**Spec:** `docs/superpowers/specs/2026-12-04-pulsar-design.md`

## Scope

The spec spans several subsystems, so it is delivered as a sequence of plans. Each later plan is written after
the one before it lands, because these spikes decide their shape.

1. **Foundation, fleet domain and spikes (this plan).**
2. Contract (`docs/protocol/`) plus `pulsar-ui` generic pages plus a Go vertical slice (Car resource: index, detail,
   create, edit, delete), plus the start of `conformance/`.
3. Rust parity for plan 2, with conformance passing on both.
4. Field breadth and relationships (BelongsTo, HasMany, MorphTo), filters, actions, lenses, metrics and dashboards.
5. Spatie integrations: permission (with hybrid code/UI management and teams), activitylog, medialibrary, tags,
   translatable, markdown, simple-excel.
6. Tools registry plus AI panel (confirmation cards, result blocks, Anthropic provider).
7. MCP server (tokens, explicit-user authorization) plus the full conformance suite.

## Global Constraints

- **Framework APIs.** Both frameworks are pre-1.0 beta. **The bundled, version-matched docs are the source of truth
  for any framework API**, ahead of this plan's sketches. Find them with:
  - Go: `.agents/skills/writing-laravel-go-apps/scripts/docs-path.sh`
  - Rust: `node .agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs`
  - If a sketch here disagrees with those docs, follow the docs and note the difference in the findings doc
    (Task 10).
- **Database:** SQLite in both apps.
  - Go: `DATABASE_URL=sqlite:storage/database.sqlite`.
  - Rust: `DB_CONNECTION=sqlite` and `DATABASE_URL=sqlite://storage/app/database.sqlite?mode=rwc`.
- **URL prefix:** default `/admin`, overridable via package options and the env var `ADMIN_PATH`.
- **No product name in code (user decision).** "Pulsar" is the name for docs and folder names, but published package names are undecided (bare `pulsar` is taken on crates.io and npm). Code,
  URLs, env vars, component names and user-facing copy use the neutral **`panel`** (or "Admin panel" in copy).
  A rename later should touch folders and these few constants, nothing else. Keep the namespace in one constant
  per package:
  - Go: `panel.Namespace = "panel"`.
  - Rust: `panel::NAMESPACE = "panel"`.
  - Use the module path `panel.local/panel`, wired with a `replace` directive.
  - Use the crate name `panel`.
  - Use `ADMIN_*` for env vars (`ADMIN_PATH`), never `PULSAR_*`.
- **Naming.** Rows taken out of rotation are **Unavailability** (table `unavailabilities`). Never "blackout".
- **Car minimum fields:** year, make, model, VIN, license plate.
- **Seed time.** Seeds are deterministic and anchored to **2026-12-07T09:00:00Z** ("seed now"). Go and Rust seeds
  produce identical rows, including ids.
- **Commits.** Commit after each task with a conventional-commit message. Never `cargo clean` without
  `--workspace`.

## Review Focus

These are the inputs most likely to bite a user that no other task's tests cover. Each one is pinned by a test in
the task named.

1. **Back-to-back bookings.** A reservation that ends exactly when another starts must **not** conflict. Ranges are
   half-open, `[start, end)`. Tasks 3 and 5: `back_to_back_is_available`.
2. **Cancelled and completed reservations never block availability.** Tasks 3 and 5:
   `cancelled_does_not_block`.
3. **Cross-company assignment is rejected.** A user from company A booking company B's car, or a driver based at
   another location, is rejected with a field-specific error, not a 500. Tasks 3 and 5: `cross_company_rejected`,
   `driver_other_location_rejected`.
4. **`ADMIN_PATH` with a trailing slash or no leading slash** (`admin/`, `/backoffice/`) normalizes to `/admin` and
   `/backoffice`. Tasks 7 and 8: `prefix_normalizes`.
5. **An Inertia partial or `X-Inertia` request to `/admin` returns JSON, not HTML**, and a stale asset version
   returns 409. Tasks 7 and 8: `inertia_json_and_version_conflict`.

---

### Task 1: Monorepo and both demo apps on SQLite

**Files:**
- Create: `.gitignore`, `README.md`
- Create (generated): `laravel-go-test/`, `laravel-rust-test/`
- Modify: `laravel-go-test/bootstrap/app.go`, `laravel-go-test/.env`, `laravel-rust-test/Cargo.toml`,
  `laravel-rust-test/.env`

**Interfaces:**
- Produces: two apps that boot on SQLite, migrate, and pass their stock tests.

- [ ] **Step 1: `git init`** in `/Users/karlm/Code/lap`. Add `.gitignore`: `node_modules/`, `target/`,
  `storage/*.sqlite`, `storage/app/*.sqlite`, `.env`, `dist/` (the exception `!pulsar-go/dist` and `!pulsar-rust/dist` is
  added in Task 6).
- [ ] **Step 2: Update the Laravel installer.** The installed CLI is 0.3.0, which has no `--go` flag. Ask the user
  before running the remote install script: `curl -fsSL https://laravel.com/install.sh | sh`.
  - Verify: `laravel new --help` lists `--go` and `--rust`.
- [ ] **Step 3: Create the apps.**
  ```bash
  laravel new laravel-go-test --go
  laravel new laravel-rust-test --rust
  ```
- [ ] **Step 4: Switch both apps to SQLite.**
  - Go: in `bootstrap/app.go`, replace `postgres.Driver` with `sqlite.Driver`, import `go.laravel.com/db/sqlite`,
    then run `go mod tidy`. Set `.env` as in Global Constraints.
  - Rust: change the `database-postgres` feature to `database-sqlite` in `Cargo.toml`. Set `.env` as in Global
    Constraints.
- [ ] **Step 5: Verify.**
  - Run in each app: `laravel migrate`. Expected: users, sessions and queue tables created.
  - Run in Go: `go test ./...`. Run in Rust: `cargo test`. Expected: PASS.
- [ ] **Step 6: Write the README.** `README.md` holds one paragraph on what Pulsar is, plus the
  folder map from the spec.
- [ ] **Step 7: Commit.** `git commit -m "chore: monorepo with Laravel Go and Rust demo apps on SQLite"`

### Task 2: Go fleet domain: models, migrations, factories, polymorphic Unavailability

**Files:**
- Create in `laravel-go-test/`:
  - `models/{company,location,car,driver,reservation,unavailability}.go`
  - `database/migrations/<timestamp>_create_fleet_tables.go`
  - `database/factories/fleet.go`
  - `tests/feature/fleet_models_test.go`
- Modify: `models/user.go`

**Interfaces:**
- Produces these Go structs, with snake_case `db` columns and `json` tags:
  - `Company{ID, Name, Logo *string, PrimaryContact, Phone, Website, Notes}`
  - `Location{ID, CompanyID, Name, Address, City, Timezone, Phone, OpeningHours db.JSON[map[string][]string]}`
  - `Car{ID, LocationID, Year int, Make, Model, VIN, LicensePlate, Color, Mileage int, FuelType string /* gas|diesel|hybrid|ev */, Seats int, Status string /* available|reserved|out|maintenance */, Notes}`
  - `Driver{ID, LocationID, Name, Phone, Email, LicenseNumber, LicenseExpiry date.Date, Rating numeric.Decimal, Status string}`
  - `User` gains `CompanyID *int64, IsAdmin bool, Title, Phone`.
  - `Reservation{ID, UserID, CarID, DriverID *int64, StartsAt, EndsAt time.Time, Status string /* pending|active|completed|cancelled */, FlightNumber *string, ArrivalAt *time.Time, CheckOutAt *time.Time, CheckOutOdometer *int, CheckOutFuel *int, CheckOutNotes, CheckInAt *time.Time, CheckInOdometer *int, CheckInFuel *int, CheckInNotes, DamageReport *string}`
  - `Unavailability{ID, UnavailableType string /* "car"|"driver" */, UnavailableID int64, StartsAt, EndsAt time.Time, Reason string /* vacation|sick|cleaning|maintenance|other */, Notes}`
  - Photos, tags and documents come in Plan 5 via medialibrary and tags. Do not add columns for them now.
- Produces factories: `factories.Company`, `Location`, `Car`, `Driver`, `Executive`, `Admin`, `Reservation`,
  `Unavailability`.

- [ ] **Step 1: Write failing tests** in `tests/feature/fleet_models_test.go`:
  - `TestCarBelongsToLocationAndCompany`: create a car through the factories, load `location` eagerly, and assert
    `car.Location.CompanyID == company.ID`.
  - `TestUnavailabilityMorphsToCarAndDriver`: create one Unavailability for a car and one for a driver. Query by
    `(unavailable_type, unavailable_id)` and assert each resolves to the right model, with `Reason` values
    `"maintenance"` and `"vacation"`.
  - `TestVINAndPlateUnique`: a second car with the same VIN fails with a unique-constraint error.
- [ ] **Step 2: Run and confirm it fails.** Run: `go test ./tests/feature -run Fleet -count=1`. Expected: FAIL,
  with the models undefined.
- [ ] **Step 3: Implement the migration, models and factories.**
  - Indexes: unique `cars.vin`, unique `cars.license_plate`, `(unavailable_type, unavailable_id)`, and
    `reservations(car_id, starts_at)`.
  - Polymorphic link:
    - If Laravel Go's bundled models docs have a morph-to relation, use it.
    - Otherwise, use the two plain columns plus a helper
      `func (u Unavailability) Subject(ctx) (any, error)`. Record which path you took for Task 10.
- [ ] **Step 4: Run and confirm it passes.** Same command. Expected: PASS.
- [ ] **Step 5: Commit.** `git commit -m "feat(go-demo): fleet domain models and migrations"`

### Task 3: Go business rules and deterministic seeds

**Files:**
- Create in `laravel-go-test/`:
  - `fleet/availability.go`
  - `fleet/reservations.go`
  - `database/seeders/fleet.go`
  - `tests/feature/fleet_rules_test.go`
  - `tests/feature/fleet_seed_test.go`
- Modify: `go.mod` (add `github.com/spatie/period-go`, the module path per its docs at
  https://spatie.be/docs/period-go/v1; add `github.com/spatie/opening-hours-go`, same pattern)

**Interfaces:**
- Produces:
  - `fleet.CarAvailable(ctx, carID int64, starts, ends time.Time, ignoreReservationID int64) (bool, error)`
  - `fleet.DriverAvailable(ctx, driverID int64, starts, ends time.Time, ignoreReservationID int64) (bool, error)`
  - `fleet.ValidateReservation(ctx, in ReservationInput) error`. It returns a validation error keyed by field: `car_id`, `driver_id`, `ends_at`, `user_id`, `starts_at`.
  - `fleet.CheckOut(ctx, id int64, odometer, fuel int, notes string) error`
  - `fleet.CheckIn(ctx, id int64, odometer, fuel int, notes, damage string) error`
  - `fleet.Cancel(ctx, id int64) error`
  - `ReservationInput{UserID, CarID int64; DriverID *int64; StartsAt, EndsAt time.Time}`
- Rules (from the spec):
  - `ends_at > starts_at`.
  - Ranges are half-open.
  - Only `pending` and `active` reservations, plus any Unavailability, block.
  - The driver must be based at the car's location.
  - The user, the car's company and the driver's company must match.
  - The pickup `starts_at` must fall within the Location's opening hours, in the location's timezone.
  - Transitions:
    - `CheckOut`: pending → active.
    - `CheckIn`: active → completed, and sets `car.mileage = odometer`.
    - `Cancel`: pending → cancelled.
    - Anything else returns an error keyed `status`.

- [ ] **Step 1: Write failing tests** in `fleet_rules_test.go`:
  - `TestOverlapBlocks`: car booked Dec 8 09:00 to Dec 10 09:00. Asking for Dec 9 to Dec 11 returns
    `CarAvailable == false`.
  - `TestBackToBackIsAvailable`: asking for Dec 10 09:00 to Dec 12 returns `true`.
  - `TestCancelledDoesNotBlock`: same as the overlap test, but the reservation is `cancelled`, so the result is
    `true`. Also check `completed`.
  - `TestUnavailabilityBlocksCarAndDriver`: a maintenance window on the car and a vacation window on the driver
    each make the matching check return `false`.
  - `TestCrossCompanyRejected`: `ValidateReservation` returns an error with key `car_id`.
  - `TestDriverOtherLocationRejected`: returns an error with key `driver_id`.
  - `TestEndsBeforeStartsRejected`: returns an error with key `ends_at`.
  - `TestPickupOutsideOpeningHoursRejected`: the location is open 08:00–20:00 and the pickup is at 22:00 local
    time, so the error has key `starts_at`.
  - `TestCheckInUpdatesMileage`: after `CheckOut` and then `CheckIn(odometer: 12345)`, the car's mileage is 12345
    and the status is `completed`.
  - `TestIllegalTransition`: `CheckIn` on a pending reservation returns an error with key `status`.
- [ ] **Step 2: Run and confirm they fail.** Run: `go test ./tests/feature -run 'Overlap|BackToBack|Cancelled|Unavailability|Cross|Driver|Ends|Pickup|CheckIn|Illegal' -count=1`.
  Expected: FAIL.
- [ ] **Step 3: Implement** `fleet/availability.go` and `fleet/reservations.go`.
  - Use `period-go` for the overlap test.
  - Use `opening-hours-go` for opening hours.
  - Transitions run in a DB transaction.
- [ ] **Step 4: Run and confirm they pass.** Same command. Expected: PASS.
- [ ] **Step 5: Write the failing seed test.** `TestFleetSeedShape`: after running the fleet seeder, assert:
  - 3 companies, 8 locations, 12 cars, 6 drivers, 9 executives, 2 admins, 20 reservations, 5 unavailabilities.
  - Car id 1 has VIN `WDDUG8FB1LA000001` and plate `FLT-0001`.
  - Every reservation passes `ValidateReservation` at creation time, against "seed now" 2026-12-07T09:00:00Z.
- [ ] **Step 6: Implement** `database/seeders/fleet.go`.
  - Register it with the app's seeder mechanism (see the bundled docs). The packages docs show
    `laravel.Seeder{Name, Run}`.
  - Use fixed literal data, not random factories:
    - Companies: Acme Holdings, Globex Corporation, Initech Partners.
    - Admins: `admin@fleet.test`, a super-admin with no company, and `coordinator@acme.test`. Password `password`
      for both.
    - Reservations mix past (completed), active (straddling seed now), upcoming (pending) and cancelled.
  - Write the full literal dataset to `docs/fleet-seed.md`, so Task 5 reproduces it exactly.
- [ ] **Step 7: Run and confirm it passes.** Run: `go test ./tests/feature -run Seed -count=1`. Expected: PASS.
- [ ] **Step 8: Commit.** `git commit -m "feat(go-demo): availability rules, reservation lifecycle, deterministic seeds"`

### Task 4: Rust fleet domain: models, migrations, factories, polymorphic Unavailability

**Files:**
- Create in `laravel-rust-test/`:
  - `src/models/{company,location,car,driver,reservation,unavailability}.rs`
  - `database/migrations/<timestamp>_create_fleet_tables.rs`
  - `tests/fleet_models.rs`
- Modify: `src/models/user.rs`, `src/models/mod.rs`

**Interfaces:**
- Produces `#[model]` structs with the **same tables, columns and types as Task 2**, in Rust types:
  - `Timestamp`, `civil::Date`, `Decimal`, `Json<…>`, and `Option<…>` for nullable columns.
  - Relationships:
    - `Location`: `#[belongs_to] company`.
    - `Car` and `Driver`: `#[belongs_to] location`.
    - `Reservation`: `user`, `car` and `driver` (optional).
- Factories match Task 2's names, in snake_case.

- [ ] **Step 1: Write failing tests** in `tests/fleet_models.rs`. Mirror Task 2:
  `car_belongs_to_location_and_company`, `unavailability_morphs_to_car_and_driver`, `vin_and_plate_unique`. Use
  `#[laravel::test] async fn …(app: Application)`.
- [ ] **Step 2: Run and confirm they fail.** Run: `cargo test --test fleet_models`. Expected: FAIL (compile error:
  models missing).
- [ ] **Step 3: Implement.**
  - Write the migrations so the resulting schema **matches Task 2's** (compare with `sqlite3 .schema` on both
    databases).
  - Polymorphic link: use `morph_to` if the bundled models docs support it. Otherwise use the plain columns plus
    `async fn subject(&self) -> laravel::Result<Unavailable>`, where `enum Unavailable { Car(Car), Driver(Driver) }`.
- [ ] **Step 4: Run and confirm they pass.** Same command. Expected: PASS.
- [ ] **Step 5: Check schema parity.** Run in each app: `sqlite3 <db> .schema > /tmp/<lang>.sql`. Then run
  `diff <(sort /tmp/go.sql) <(sort /tmp/rust.sql)`. Expected: differences only in migration-table bookkeeping.
  Explain any others in Task 10.
- [ ] **Step 6: Commit.** `git commit -m "feat(rust-demo): fleet domain models and migrations"`

### Task 5: Rust business rules and deterministic seeds

**Files:**
- Create in `laravel-rust-test/`:
  - `src/fleet/{mod,availability,reservations}.rs`
  - `database/seeders/fleet.rs` (location per the bundled docs)
  - `tests/fleet_rules.rs`
  - `tests/fleet_seed.rs`
- Modify: `Cargo.toml` (add the `period-rust` and `opening-hours-rust` crates; crate names per
  https://spatie.be/docs/period-rust and https://spatie.be/docs/opening-hours-rust)

**Interfaces:**
- Produces the same functions as Task 3, in snake_case, async, returning `laravel::Result<…>`.
  - Validation errors use the same field keys.
  - `ReservationInput { user_id, car_id, driver_id: Option<i64>, starts_at, ends_at }`.

- [ ] **Step 1: Write the failing tests.** Port each test from Task 3, Step 1, under its snake_case name, with the
  same values and assertions.
- [ ] **Step 2: Run and confirm they fail.** Run: `cargo test --test fleet_rules`. Expected: FAIL.
- [ ] **Step 3: Implement** with the same semantics as Task 3.
- [ ] **Step 4: Run and confirm they pass.** Expected: PASS.
- [ ] **Step 5: Write the seed test and seeder** to reproduce `docs/fleet-seed.md` exactly. Run
  `fleet_seed_shape` with the same counts and the same car 1 VIN and plate.
- [ ] **Step 6: Check data parity.** Seed both apps, then compare `sqlite3 <db> "select * from cars order by id"`
  (and the same for reservations and unavailabilities). Expected: identical output.
- [ ] **Step 7: Commit.** `git commit -m "feat(rust-demo): availability rules, reservation lifecycle, seeds matching Go"`

### Task 6: `pulsar-ui` skeleton bundle

**Files:**
- Create `pulsar-ui/`:
  - `package.json`, `vite.config.ts`, `tsconfig.json`, `components.json` (shadcn)
  - `src/app.tsx`
  - `src/pages/Panel/Hello.tsx`
  - `src/pages/Panel/Hello.test.tsx`
  - `scripts/sync-dist.mjs`
- Modify: `.gitignore` (add `!pulsar-go/dist`, `!pulsar-rust/dist`)

**Interfaces:**
- Produces:
  - A built bundle with `manifest.json`, served from base `/vendor/panel/`.
  - The page component `Panel/Hello`, which renders `props.message` and `props.user.name`.
  - `npm run build` writes to `pulsar-ui/dist`, then copies it to `pulsar-go/dist` and `pulsar-rust/dist`.

- [ ] **Step 1: Write the failing test.** `Hello.test.tsx` uses Vitest and Testing Library. Render
  `<Hello message="Admin panel is alive" user={{name:"Ada"}} />`, then assert that the text "Admin panel is alive" and "Ada" are
  present.
- [ ] **Step 2: Run and confirm it fails.** Run: `npm test` in `pulsar-ui`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - Initialize Vite, React, TypeScript and Tailwind, then `npx shadcn@latest init` and add the `card` component.
  - `vite.config.ts`: `base: '/vendor/panel/'`, `publicDir: false`, `build.manifest: true`, `outDir: 'dist'`,
    input `src/app.tsx`.
  - `app.tsx` calls `createInertiaApp` and resolves `./pages/**/*.tsx` through `import.meta.glob`.
  - `Hello.tsx` uses the shadcn `Card`.
  - `scripts/sync-dist.mjs` copies `dist/` to `../pulsar-go/dist` and `../pulsar-rust/dist`.
  - `"build": "vite build && node scripts/sync-dist.mjs"`.
- [ ] **Step 4: Run and verify.** Run `npm test && npm run build`. Expected:
  - The tests pass.
  - `pulsar-go/dist/.vite/manifest.json` and `pulsar-rust/dist/.vite/manifest.json` exist.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-ui): skeleton Inertia bundle synced into both packages"`

### Task 7: Spike 1 (Go): `pulsar-go` mounts `/admin` and serves its own Inertia page

**Files:**
- Create `pulsar-go/`: `go.mod` (module `panel.local/panel`, package `panel`), `panel.go`, `inertia.go`, `views/app.html`,
  `prefix_test.go`
- Modify in `laravel-go-test/`:
  - `go.mod`: add `require panel.local/panel v0.0.0` and `replace panel.local/panel => ../pulsar-go`.
  - `bootstrap/app.go`: add to `Packages`.
- Create: `laravel-go-test/tests/feature/panel_mount_test.go`

**Interfaces:**
- Produces:
  - `const Namespace = "panel"`
  - `type Options struct { Path string; Gate func(r *web.Request) (bool, error) }`
  - `func New(configure ...func(*Options)) *Panel`, where `Lap` implements `laravel.Package`.
  - `func NormalizePath(p string) string`
  - `func (p *Panel) Render(r *web.Request, component string, props map[string]any) *web.Response`. Pulsar's own Inertia
    render, which later plans use for every page.
- Behavior:
  - `Path` defaults to `ADMIN_PATH`, then `/admin`.
  - `GET {Path}` requires an authenticated user.
    - Guest: redirect to login.
    - Gate false: 403.
    - Gate true: render component `Panel/Hello` with props `message: "Admin panel is alive"` and `user.name`.
  - Assets are embedded from `dist/` and served at `/vendor/panel/`.

- [ ] **Step 1: Write failing tests.**
  - `pulsar-go/prefix_test.go` → `TestPrefixNormalizes`: a table of `"" → "/admin"`, `"admin/" → "/admin"`,
    `"/backoffice/" → "/backoffice"` and `"/a/b" → "/a/b"`.
  - `laravel-go-test/tests/feature/panel_mount_test.go`:
    - `TestGuestRedirectedToLogin`
    - `TestNonAdminForbidden` (403)
    - `TestAdminSeesHelloPage`: the HTML response contains `/vendor/panel/` and the page data's component is
      `Panel/Hello`.
    - `TestInertiaJSONAndVersionConflict`:
      - With `X-Inertia: true` and the current version, the response is JSON with `component == "Panel/Hello"`.
      - With a wrong `X-Inertia-Version`, the response is 409 with an `X-Inertia-Location` header.
- [ ] **Step 2: Run and confirm they fail.** Run `go test ./...` in `pulsar-go`, and
  `go test ./tests/feature -run 'Guest|NonAdmin|AdminSees|InertiaJSON' -count=1` in the app. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - Register routes with `app.Web` inside `route.Prefix(path).Middleware(auth.Authenticate{})`.
  - Serve assets with `app.Assets(Namespace, distFS)`.
  - For `Render`:
    - **First try** the framework's Inertia with Pulsar's own root view, registered through
      `app.Views(Namespace, viewsFS)`. The root view loads Pulsar's manifest entry via `vendorAsset` rather than the
      app's Vite.
    - **If** the framework's Inertia cannot be pointed at a package's root view and components, implement the
      Inertia protocol directly in `inertia.go`:
      - The page object is `{component, props, url, version}`.
      - `X-Inertia` requests get a JSON response with `X-Inertia: true` and `Vary: X-Inertia`.
      - A mismatched `X-Inertia-Version` on a GET returns 409 with `X-Inertia-Location`.
      - The version is the sha256 of the embedded manifest.
    - Record which path worked for Task 10.
  - `Gate` defaults to deny-all, so the app must supply it. The demo passes a gate that checks `IsAdmin`.
- [ ] **Step 4: Run and confirm they pass.** Same commands. Expected: PASS.
- [ ] **Step 5: Check by hand.** Run `laravel dev`, log in as `admin@fleet.test`, and visit `/admin`. Expected: the
  shadcn card shows "Admin panel is alive".
- [ ] **Step 6: Commit.** `git commit -m "spike(pulsar-go): mount /admin and serve Pulsar's own Inertia bundle"`

### Task 8: Spike 1 (Rust): `pulsar-rust` mounts `/admin` and serves its own Inertia page

**Files:**
- Create `pulsar-rust/`: `Cargo.toml` (crate `panel`, `laravel-rust` with `default-features = false` and only the
  needed features), `src/lib.rs`, `src/inertia.rs`, `resources/views/app.html`
- Modify in `laravel-rust-test/`:
  - `Cargo.toml`: `panel = { path = "../pulsar-rust" }`
  - `src/app.rs`: `with_providers`
- Create: `laravel-rust-test/tests/panel_mount.rs`

**Interfaces:**
- Produces:
  - `pub const NAMESPACE: &str = "panel"`
  - `pub struct PanelServiceProvider { path: Option<String>, gate: Gate }`
  - `PanelServiceProvider::new().path("/admin").gate(|user: &User| user.is_admin)`
  - `pub fn normalize_path(p: &str) -> String`
  - `pub async fn render(request: &Request, component: &str, props: Props) -> laravel::Result<Response>`
- Behavior matches Task 7 exactly. `ADMIN_PATH` is read in the provider's `config()`.

- [ ] **Step 1: Write failing tests.**
  - Unit test `prefix_normalizes` with the same table as Task 7.
  - `tests/panel_mount.rs`: `guest_redirected_to_login`, `non_admin_forbidden`, `admin_sees_hello_page` and
    `inertia_json_and_version_conflict`, with the same assertions as Task 7.
- [ ] **Step 2: Run and confirm they fail.** Run: `cargo test` in both crates. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - Use the same strategy order as Task 7.
  - Try the framework's `inertia::Middleware::root_view` first.
  - Fall back to speaking the Inertia protocol directly in `src/inertia.rs`.
  - Serve assets via `app.routing().assets(NAMESPACE, laravel::embed!("dist"))`.
- [ ] **Step 4: Run and confirm they pass.** Expected: PASS.
- [ ] **Step 5: Check by hand.** Visit `/admin` as the admin. Expected: the same card as in Go.
- [ ] **Step 6: Commit.** `git commit -m "spike(pulsar-rust): mount /admin and serve Pulsar's own Inertia bundle"`

### Task 9: Spikes 2 and 4: generic field read/write, and explicit-user authorization

**Files:**
- Create:
  - `pulsar-go/resource.go`, `pulsar-go/resource_test.go`
  - `pulsar-rust/src/resource.rs`
  - `laravel-go-test/admin/car_resource.go`, `laravel-go-test/policies/car.go`,
    `laravel-go-test/tests/feature/panel_resource_test.go`
  - `laravel-rust-test/src/admin/car_resource.rs`, `laravel-rust-test/src/policies/car.rs`,
    `laravel-rust-test/tests/panel_resource.rs`

**Interfaces:**
- Go:
  - `type Field struct { Attribute string; Label string; Kind string /* "text"|"number" */ }`
  - `type Resource[M, U any] struct { Name string; Fields []Field; Policy Policy[M, U] }`. `U` is the app's
    user model. The package never imports the app, so it can't name `models.User`.
  - `type Policy[M, U any] struct { View, Update func(m *M) auth.Ability[U] }`
  - `func (res Resource[M, U]) Validate() error`: every `Field.Attribute` must match a `db` tag (or a default
    snake_case name) on `M`, found through reflection. Unknown attributes fail at boot with
    `panel: Car has no column "vinn"`.
  - `func (res Resource[M, U]) Read(ctx, as *U, id int64) (map[string]any, error)`
  - `func (res Resource[M, U]) Update(ctx, as *U, id int64, values map[string]any) error`
- Rust:
  - `trait Resource { type Model; fn name() -> &'static str; fn fields() -> Vec<Field>; }`
  - `Field` binds a typed column, e.g. `Field::text("license_plate", Car::license_plate)`.
  - `async fn read<R: Resource>(as_user: &User, id: i64) -> laravel::Result<serde_json::Value>`
  - `async fn update<R: Resource>(as_user: &User, id: i64, values: serde_json::Map<..>) -> laravel::Result<()>`
- **Authorization rule (both).** `Read` and `Update` authorize by passing `as` **explicitly**:
  - Go: `auth.AuthorizeFor(ctx, as, policy…)`.
  - Rust: `as_user.authorize(CarPolicy::update, &car)`.
  - They never read a session user.
- **Demo `CarPolicy`:** view and update are allowed if the user is admin and (the user has no company, or
  `car.location.company_id == user.company_id`). The Rust `before` hook grants everything to the super-admin.

- [ ] **Step 1: Write failing tests**, the same in both apps (snake_case in Rust):
  - `TestUnknownAttributeFailsValidation` (Go only; in Rust this is a compile error by construction):
    `Fields: [{Attribute:"vinn"}]` makes `Validate()` return an error containing `has no column "vinn"`.
  - `TestGenericReadReturnsDeclaredFieldsOnly`: a resource that declares `year`, `make`, `model`, `vin` and
    `license_plate`. `Read` returns exactly those five keys with the seeded car 1 values.
  - `TestGenericUpdateWritesDeclaredFields`: `Update(…, {"license_plate":"NEW-0001","mileage":999})` with
    `mileage` declared. Re-reading shows both values changed.
  - `TestUpdateIgnoresUndeclaredAttributes`: `{"status":"out"}`, when `status` is not declared, returns a
    validation error keyed `status`. The row is unchanged.
  - `TestExplicitUserNoSession`: called with no HTTP request or session:
    - The Acme coordinator reading a Globex car gets a 403 or 404 error.
    - The super-admin succeeds.
    - The coordinator reading an Acme car succeeds.
  - Rust only: `before_hook_applies_with_explicit_user`. The super-admin path succeeds **because of** `before`,
    so the test asserts that the policy's own ability function returns false for that user.
- [ ] **Step 2: Run and confirm they fail.** Run the Go and Rust test commands. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - Go: reflection over `db` tags. Writes go through `model.Query[M]().Where("id", id).Update(ctx, db.Values{…})`.
  - Rust:
    - Writes go through the model's `update_values(values!{…})` keyed by column name if the bundled docs allow
      string keys.
    - Otherwise use `db::table(R::Model::TABLE).where_("id", id).update(...)`.
    - Reads serialize the model and project the declared keys.
  - Record which write path worked for Task 10.
- [ ] **Step 4: Run and confirm they pass.** Expected: PASS in both.
- [ ] **Step 5: Commit.** `git commit -m "spike: generic field read/write and explicit-user authorization in Go and Rust"`

### Task 10: Spike findings and plan 2 inputs

**Files:**
- Create: `docs/superpowers/spikes/2026-12-04-findings.md`
- Modify: `docs/superpowers/specs/2026-12-04-pulsar-design.md`, the "Risks to tackle first" section: mark each risk
  as resolved and link the findings.

**Interfaces:**
- Produces: for each of the four spikes, which path worked in Go and in Rust, with file references, and any
  framework doc discrepancies.
  - Spike 1: framework Inertia or the Pulsar-owned protocol.
  - Spike 2: Rust write path.
  - Spike 3: morph support.
  - Spike 4: explicit-user authorization, including whether Go's `Resource[M, U]` generic over the user type held up.
- The findings also cover any spec changes the spikes force, written as proposals for the user to approve, and
  what plan 2 must assume.

- [ ] **Step 1: Run every suite** to confirm the base is green:
  - `go test ./...` in `pulsar-go` and `laravel-go-test`
  - `cargo test` in `pulsar-rust` and `laravel-rust-test`
  - `npm test` in `pulsar-ui`
  - Expected: all PASS.
- [ ] **Step 2: Write the findings doc** with the contents in the Interfaces block. Update the spec's risks
  section.
- [ ] **Step 3: Commit.** `git commit -m "docs: spike findings and resolved risks"`
