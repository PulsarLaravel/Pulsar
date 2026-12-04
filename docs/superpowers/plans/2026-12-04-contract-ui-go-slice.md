# Contract, UI Pages, Login and Go Car Slice Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An admin signs in on Pulsar's own login page and manages the demo's cars from `/admin` in the Go app:
list, search, view, create, edit, delete. Every screen is described by a versioned JSON contract that the UI is
typed against and a new conformance suite checks.

**Architecture:**
- **Contract.** JSON Schema files in `docs/protocol/` describe every page's props. Example payloads sit beside
  them. `pulsar-ui` generates its TypeScript types from the schemas and renders its pages from the examples in
  tests.
- **Go package.** `pulsar-go` gains:
  - its own login, logout and guest redirect
  - shared props
  - a resource registry that serves index, detail, form, store, update and destroy from field declarations
- **Rust package.** `pulsar-rust` gains the same login, the same shared props, and the boot check approved for
  `replacing_inertia`. Rust resource pages are plan 3.
- **Conformance.** `conformance/` replays scenarios in both demo apps' test suites and checks the captured page
  objects against the schemas. Where a scenario runs in both languages, it also compares Go with Rust.

**Tech Stack:**
- Go: Laravel Go v0.2.0 (`go.laravel.com`)
- Rust: Laravel Rust 0.2.0 (`laravel-rust`)
- Database: SQLite
- Front end: Node 26, npm 11, Vite 8, React, TypeScript, shadcn/ui, `@inertiajs/react` ^3.11, Vitest
- Schema tooling: `ajv` (with `ajv-formats`) and `json-schema-to-typescript`

**Spec:** `docs/superpowers/specs/2026-12-04-pulsar-design.md`. Read it with
`docs/superpowers/spikes/2026-12-04-findings.md`.

## Global Constraints

- **Framework APIs.** The bundled, version-matched docs are the source of truth for any framework API, ahead of
  this plan's sketches:
  - Go: `/Users/karlm/go/pkg/mod/go.laravel.com@v0.2.0/docs`
  - Rust: `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-0.2.0/docs`
- **Naming.** Code uses the neutral name `panel` (Go module `panel.local/panel`, Rust crate `panel`, namespace
  `panel`, assets at `/vendor/panel/`). "Pulsar" appears only in docs and folder names.
- **Default path.** `/admin`. `ADMIN_PATH` or the package option overrides it.
- **Login.** Nova-style `GET`/`POST {prefix}/login` and `POST {prefix}/logout`, rendered as a shadcn page from
  Pulsar's bundle.
  - Guests under the prefix go to it.
  - It signs in through the app's session guard (Go `auth.Attempt`, Rust `Auth<User>::attempt`).
  - It throttles failed attempts.
  - A signed-in user who fails the gate gets a 403.
- **Shared props.** Panel pages never receive the app's shared props. Pulsar shares `panel`, `auth`,
  `navigation`, flash and validation errors. Apps add to these through a Pulsar hook.
- **Timestamps in the contract.** RFC 3339, UTC, `Z` suffix, whole seconds (`2026-12-07T09:00:00Z`). Dates
  without a time are `YYYY-MM-DD`. A database string is never passed through.
- **Comparisons.** Conformance compares parsed JSON, never bytes.
- **Rules from plan 1:**
  - Validation and policies run on the server for every path.
  - An agent or a form can never do what the admin couldn't do by clicking.
- **Code style:**
  - No comments in code (a hook enforces this).
  - No single-letter names, except Go's `t` and `fake`.
  - Inline single-use variables.
  - Ternaries split across lines.
  - Guard clauses, not nesting.
- **Bootable after every task.** `node scripts/smoke.mjs` must pass before a task's ledger line. It seeds and
  serves both apps, signs in as `admin@fleet.test` / `password` (at `/admin/login` once it exists, otherwise
  `/login`), and checks that `/admin` renders a `Panel/` page that loads `/vendor/panel/app.js`. Use
  `node scripts/smoke.mjs --serve` to keep both apps running for a hand check (Go on 8101, Rust on 8102).
- **Docs ship with the package** (spec, Agent skills). User docs go in `pulsar-go/docs/` and `pulsar-rust/docs/`,
  not `docs/pulsar/`. A task that adds or changes a user-facing API updates those docs.
- **Git.** Commit after each task's steps. Nothing is pushed.
- **Never** run `cargo clean` without `--workspace`.

## Review Focus

1. **`?page=` out of range or garbage** (`0`, `-3`, `abc`, `999`). Expected: page 1, or an empty last page, never
   a 500. The test is in Task 6.
2. **A duplicate VIN on create, and an edit that keeps a car's own VIN.** Expected: create gets a 422 on `vin`;
   the edit saves. The test is in Task 7.
3. **A location from another company posted in the form.** Expected: a 422 on `location_id`, never a car moved to
   another tenant. The test is in Task 7.
4. **Deleting a car that has reservations.** Expected: a refusal with a message, not a foreign-key 500. The test
   is in Task 7.
5. **Search terms containing `%` or `_`.** Expected: the characters match literally, not as SQL wildcards. The
   test is in Task 6.

---

## Contract reference (used by Tasks 1, 2, 5, 6, 7, 8)

**Routes** (identical in Go and Rust). `{p}` is the normalized prefix; `{key}` is a resource's URI key, such as
`cars`.

| Method | Path | Name | Result |
|---|---|---|---|
| GET | `{p}/login` | `panel.login` | `Panel/Login`; a signed-in user is redirected to `{p}` |
| POST | `{p}/login` | | Redirect to the intended URL (only if it is under `{p}`), otherwise `{p}` |
| POST | `{p}/logout` | `panel.logout` | Redirect to `{p}/login` |
| GET | `{p}` | `panel.home` | `Panel/Dashboard` |
| GET | `{p}/resources/{key}` | `panel.index` | `Panel/ResourceIndex`; `?search=&page=` |
| GET | `{p}/resources/{key}/new` | `panel.create` | `Panel/ResourceForm`, mode `create` |
| POST | `{p}/resources/{key}` | `panel.store` | Redirect to the detail page, flash `toast` |
| GET | `{p}/resources/{key}/{id}` | `panel.show` | `Panel/ResourceDetail` |
| GET | `{p}/resources/{key}/{id}/edit` | `panel.edit` | `Panel/ResourceForm`, mode `edit` |
| PUT | `{p}/resources/{key}/{id}` | `panel.update` | Redirect to the detail page, flash `toast` |
| DELETE | `{p}/resources/{key}/{id}` | `panel.destroy` | Redirect to the index, flash `toast` |

Error responses:
- An unknown `{key}`, a missing record, or a policy that denies as not found → 404.
- Any other policy denial → 403.
- Validation failures redirect back with Inertia `errors`, which hold the first message per attribute.

**Shared props** (every panel page, including Login):
- `panel`: `{name, path}`. `name` comes from the `Name` option and defaults to `"Admin"`.
- `auth`: `{user: {id, name, email} | null}`
- `navigation`: `[{key, label, href}]`. It lists only resources whose `ViewAny` allows the user, and is `[]` for
  guests.
- App additions from the hook. Pulsar's own keys win on a clash.

**Field descriptor:**

```
{
  attribute,
  label,
  component: "text" | "number" | "select" | "datetime",
  required: bool,
  min?, max?, suffix?, grouped?,
  options?: [{value, label}],
  visibility: {index, detail, form}
}
```

- `max` on a text field is a length limit.
- Numbers display as plain digits unless `grouped` is true (Task 2 ruling).
- `datetime` fields are read-only (`visibility.form == false`). Their values are contract timestamps.

**Page props:**
- `Panel/ResourceIndex`:
  - `resource: {key, label, singular_label, can_create}`
  - `fields`: those visible on the index
  - `rows: [{id, values, can: {view, update, delete}}]`
  - `pagination: {page, per_page, total, last_page}`
  - `search`
  - Order is `id` descending. `per_page` is 25.
- `Panel/ResourceDetail`: `resource`, `fields` (those visible on detail), and
  `record: {id, values, can: {update, delete}}`.
- `Panel/ResourceForm`: `resource`, `mode`, `fields` (those visible on the form), `values`, and
  `action: {method, url}`.
- `Panel/Login`: shared props only.
- `Panel/Dashboard`: shared props only for now. Plan 4 adds cards.

**Validation messages.** These are Pulsar's own text, identical in both languages. `{label}` is the field label in
lower case.

| Rule | Message |
|---|---|
| required | `The {label} field is required.` |
| text `max` | `The {label} field must not be longer than {max} characters.` |
| number `min` | `The {label} field must be at least {min}.` |
| number `max` | `The {label} field must not be greater than {max}.` |
| select | `The selected {label} is invalid.` |
| unique | `The {label} has already been taken.` |
| type | `The {label} field must be a whole number.` / `… must be a text value.` (as plan 1's coercion, with the label lower-cased) |
| login failure | `email`: `These credentials do not match our records.` |
| login throttle | `email`: `Too many login attempts. Please try again in {seconds} seconds.` |

**Login throttle.** 5 failed attempts per minute, keyed by lower-cased email plus IP. A success clears the count.

---

### Task 1: The contract

**Files:**
- Create `docs/protocol/`:
  - `README.md`
  - `shared.schema.json`, `field.schema.json`, `resource-index.schema.json`, `resource-detail.schema.json`,
    `resource-form.schema.json`, `login.schema.json`, `dashboard.schema.json`
  - `examples/*.json`
- Create:
  - `pulsar-ui/scripts/protocol-types.mjs`
  - `pulsar-ui/src/protocol.ts` (generated)
  - `pulsar-ui/src/protocol.test.ts`
- Modify `pulsar-ui/package.json`:
  - devDependencies: `ajv`, `ajv-formats`, `json-schema-to-typescript`
  - script: `"protocol:types": "node scripts/protocol-types.mjs"`

**Interfaces:**
- Produces:
  - Schema `$id`s of the form `https://panel.local/protocol/v0/<name>.schema.json`.
  - Each page schema is the full Inertia `props` object, shared props included, through `allOf` with
    `shared.schema.json`.
  - `docs/protocol/examples/<Component-with-slash-as-dash>.json`, for example `Panel-ResourceIndex.json`, each
    holding one valid props object built from the seeded fleet (car 1, `FLT-0001`, mileage 8250).
  - TypeScript exports `SharedProps`, `FieldDescriptor`, `ResourceIndexProps`, `ResourceDetailProps`,
    `ResourceFormProps`, `LoginProps` and `DashboardProps` from `src/protocol.ts`.
  - The pattern for every timestamp: `^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$`.

- [ ] **Step 1: Write failing tests** in `pulsar-ui/src/protocol.test.ts`:
  - `every example validates against its page schema`: map each example file name to its schema and assert
    `ajv.validate` is true, printing `ajv.errorsText()` on failure.
  - `a timestamp with an offset is rejected`: copy the detail example, set its `updated_at` value to
    `2026-12-07T09:00:00+00:00`, and expect validation to fail.
  - `an unknown field component is rejected`: `component: "colour"` fails.
  - `generated types are current`: running the generator into a string equals `src/protocol.ts` on disk.
- [ ] **Step 2: Run and confirm failure.** Command: `cd pulsar-ui && npx vitest run src/protocol.test.ts`.
  Expected: FAIL (no schemas).
- [ ] **Step 3: Write the schemas, examples and README.** Follow the Contract reference exactly.
  - Set `additionalProperties: false` on every object except `values` and the shared-props hook area.
  - The README lists every schema, the route table, the timestamp rule and the validation messages.
- [ ] **Step 4: Write `scripts/protocol-types.mjs`.** It compiles every schema with `json-schema-to-typescript`,
  writes `src/protocol.ts`, and exports a `generate()` function that the test reuses. Then run
  `npm run protocol:types`.
- [ ] **Step 5: Run and confirm success.** Command: `npx vitest run`. Expected: PASS, including the existing bundle
  tests.
- [ ] **Step 6: Commit.** Run `git add docs/protocol pulsar-ui`, then
  `git commit -m "feat(protocol): v0 page contract with schemas, examples and generated types"`.

### Task 2: `pulsar-ui` generic pages

**Files:**
- Create in `pulsar-ui/src/`:
  - `layouts/PanelLayout.tsx`
  - `fields/index.ts`, `fields/TextField.tsx`, `fields/NumberField.tsx`, `fields/SelectField.tsx`,
    `fields/DateTimeField.tsx`
  - `pages/Panel/{Login,Dashboard,ResourceIndex,ResourceDetail,ResourceForm}.tsx`, each with a `.test.tsx` beside
    it
- Add shadcn components as needed: `button`, `input`, `label`, `table`, `alert-dialog`, `select`, `sonner`.
- Delete `pages/Panel/Hello.tsx` and its test.
- Modify:
  - `src/bundle.test.ts`: mount `Panel/Login` from its example instead of Hello, and expect the text "Sign in".
  - `scripts/mount-bundle.mjs`: take the component and the example path as arguments.

**Interfaces:**
- Consumes: Task 1's types and examples.
- Produces:
  - The `fields` registry maps `component` to `{Index, Detail, Form}` React components.
  - `Form` receives `{field, value, error, name}`.
  - `PanelLayout` renders the sidebar from `navigation`, shows `panel.name`, has a sign-out button that POSTs
    `{panel.path}/logout`, and raises a toast from `flash.toast`.

- [ ] **Step 1: Write failing tests.** Each test renders the page with its example file's props through a test
  helper that wraps the page in Inertia's test context.
  - `Login.test.tsx`:
    - The page has email, password and "Remember me" inputs and a "Sign in" button.
    - With `errors.email` set, it shows the message.
  - `ResourceIndex.test.tsx`:
    - It renders one header per field label.
    - It renders the row for `FLT-0001`, with `8,250 mi` for the mileage suffix.
    - It hides "Create Car" when `can_create` is false.
    - The search input submits `?search=`.
  - `ResourceDetail.test.tsx`:
    - It shows each label and value.
    - The datetime shows a localized value, not the raw `Z` string.
    - "Delete" opens a confirm dialog, and confirming issues `DELETE` to the record URL.
  - `ResourceForm.test.tsx`:
    - Create mode posts to `action.url`.
    - A server error on `vin` shows under the VIN input.
    - The select lists the example's options.
    - Datetime fields are absent.
  - `PanelLayout`, covered through `Dashboard.test.tsx`:
    - The navigation shows "Cars" linking to `/admin/resources/cars`.
    - A `flash.toast` appears.
- [ ] **Step 2: Run and confirm failure.** Command: `npx vitest run`. Expected: FAIL (the modules are missing).
- [ ] **Step 3: Implement the pages, layout and field components.**
  - Use shadcn primitives throughout.
  - Use Inertia `<Form>` / `router` for every request.
  - Format numbers with `Intl.NumberFormat`.
  - Format timestamps with `Intl.DateTimeFormat` in the browser's zone.
- [ ] **Step 4: Run and confirm success.** Commands: `npx vitest run && npm run build && node scripts/sync-dist.mjs`.
  Expected: all tests PASS, and the bundle test mounts Login from the shipped `dist/app.js`.
- [ ] **Step 5: Commit.** `git add pulsar-ui pulsar-go/dist pulsar-rust/dist`, then
  `git commit -m "feat(pulsar-ui): login, dashboard and resource pages from the contract"`.

### Task 3: Go login, logout, guest redirect and shared props

**Files:**
- Create in `pulsar-go/`: `login.go`, `share.go`
- Modify: `pulsar-go/panel.go`
- Delete from `laravel-go-test/`:
  - the login and logout routes in `routes/web.go`
  - `handlers/sessions/`
  - `resources/js/pages/Auth/Login.tsx`
- Create: `laravel-go-test/tests/feature/panel_login_test.go`
- Modify: `laravel-go-test/tests/feature/panel_mount_test.go`. Hello becomes Dashboard, and the guest now
  redirects to `/admin/login`.

**Interfaces:**
- Consumes: the route table and messages in the Contract reference.
- Produces:
  - `Options` gains `Name string` and `Share func(r *web.Request) (map[string]any, error)`.
  - `Options.User` stays. It must return an object that encodes `id`, `name` and `email`.
  - An unexported `authenticate` middleware replaces `auth.Authenticate{}` on the panel group. A guest gets a
    redirect to `{p}/login`, and the session stores the intended URL.
  - `panel.Render` merges the shared props into every page.

- [ ] **Step 1: Write failing tests** in `panel_login_test.go`. Each test uses the seeded fleet. The admin is
  `admin@fleet.test` / `password`.
  - `TestGuestRedirectedToPanelLogin`: GET `/admin/resources/cars` → 302 `Location: /admin/login`.
  - `TestLoginPageRendersWithSharedProps`:
    - The component is `Panel/Login`.
    - `panel == {name: "Admin", path: "/admin"}`.
    - `auth.user` is null.
    - `navigation == []`.
  - `TestAdminSignsInAndReturnsToIntendedPage`: GET `/admin/resources/cars` as a guest, then POST the correct
    credentials → 302 to `/admin/resources/cars`.
  - `TestIntendedURLOutsidePanelIgnored`: put `/somewhere-else` in the session as the intended URL, then sign in
    → 302 to `/admin`.
  - `TestWrongPasswordShowsCredentialsError`: the `email` error equals the login-failure message.
  - `TestFailedLoginsAreThrottled`:
    - 5 wrong passwords, then the correct password → `email` error starting with `Too many login attempts.`
    - The user is still a guest.
  - `TestSignedInVisitorSkipsLoginPage`: GET `/admin/login` as the admin → 302 `/admin`.
  - `TestNonAdminSignsInAndGetsForbidden`: sign in as a seeded executive, then GET `/admin` → 403.
  - `TestLogoutEndsSession`: POST `/admin/logout` → 302 `/admin/login`, and a following GET `/admin` redirects to
    login.
  - `TestAppSharedPropsDoNotLeakIntoPanel`: the app's own `share` keys (such as `name`) are absent from the panel
    page's props.
  - `TestShareHookAddsPropsButCannotOverridePanelKeys`: configure `Share` to return
    `{"support_email": "help@fleet.test", "panel": "x"}` → `support_email` is present, and `panel.path` is still
    `/admin`.
- [ ] **Step 2: Run and confirm failure.** Command:
  `cd laravel-go-test && go test ./tests/feature -run 'Panel|Login|Logout|Share|Guest|Intended|Throttled|Forbidden' -count=1`.
  Expected: FAIL.
- [ ] **Step 3: Implement.**
  - Throttling uses `rate.Check`, `rate.Hit` and `rate.Clear` with key `panel-login:<lower(email)>|<ip>` and
    `rate.PerMinute(5)`.
  - Sign-in uses `auth.Attempt`, regenerates the session, and honours `remember`.
  - The home route renders `Panel/Dashboard`.
  - Remove the demo's login, then confirm `laravel route:list` shows no `/login`.
- [ ] **Step 4: Run and confirm success.** Commands: `go test ./... -count=1` in `pulsar-go` and in
  `laravel-go-test`. Expected: all ok.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-go): panel login, logout, guest redirect and shared props"`.

### Task 4: Rust login, shared props and the `replacing_inertia` boot check

**Files:**
- Create in `pulsar-rust/src/`: `login.rs`, `share.rs`
- Modify: `pulsar-rust/src/lib.rs`
- Delete the Rust demo's login:
  - its routes
  - `src/http/handlers/sessions.rs`
  - `resources/js/pages/Auth/Login.tsx`
- Create: `laravel-rust-test/tests/panel_login.rs`
- Modify: `laravel-rust-test/tests/panel_mount.rs` (Hello becomes Dashboard)
- Create: `pulsar-rust/docs/installation.md` (including the `replacing_inertia` call) and
  `pulsar-rust/docs/login.md` (login, throttle, shared props and the share hook)

**Interfaces:**
- Consumes: the Contract reference and Task 3's behaviour, which Rust must match exactly.
- Produces:
  - `PanelServiceProvider` gains `.name(&str)` and
    `.share(Fn(&Request) -> BoxFuture<laravel::Result<serde_json::Map<String, Value>>>)`. Use the simplest async
    closure form the docs allow, and ledger a ruling if it differs.
  - `register()` returns an error when `replacing_inertia` wasn't called, with this message:
    `panel: call .replacing_inertia::<HandleInertiaRequests>() on PanelServiceProvider so panel routes skip the app's Inertia middleware`
  - Rust navigation is `[]` until plan 3 registers resources.

- [ ] **Step 1: Write failing tests** in `panel_login.rs`. They are the same eleven behaviours as Task 3, in
  snake_case names (`guest_redirected_to_panel_login`, …). Add
  `boot_fails_without_replacing_inertia`: configure an app without the call, assert that boot errors, and assert
  the message contains `replacing_inertia`.
- [ ] **Step 2: Run and confirm failure.** Command: `cd laravel-rust-test && cargo test --test panel_login`.
  Expected: FAIL.
- [ ] **Step 3: Implement** with `rate::check`, `rate::hit` and `rate::clear`, `Auth<User>::attempt` and
  `Redirect::intended`, using the same key, limits and messages as Go.
- [ ] **Step 4: Run and confirm success.** Commands: `cargo test` in `pulsar-rust` and `laravel-rust-test`, and
  `cargo clippy --all-targets`. Expected: all pass, no warnings.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-rust): panel login, shared props and replacing_inertia boot check"`.

### Task 5: Go resource registry, field declarations and navigation

**Files:**
- Create in `pulsar-go/`: `fields.go`, `registry.go`, `fields_test.go`
- Modify:
  - `pulsar-go/resource.go`: the Policy gains abilities, and the Resource gains `Key`, `Label` and `Scope`
  - `pulsar-go/panel.go`: `Options.Resources`
- Replace `laravel-go-test/admin/car_resource.go` with `laravel-go-test/admin/cars.go`
- Modify:
  - `laravel-go-test/policies/car.go`: add `ViewAnyCar`, `CreateCar`, `DeleteCar`
  - `laravel-go-test/bootstrap/app.go`
  - `laravel-go-test/tests/feature/panel_resource_test.go`
- Create `pulsar-go/docs/`: `installation.md`, `login.md`, `resources.md` (registry, fields, rules, policy,
  scope) with the Cars resource as the worked example

**Interfaces:**
- Produces:
  - Field constructors and chainable setters:
    - `panel.Text(label, attribute string) Field`
    - `panel.Number(label, attribute string) Field`
    - `panel.Select(label, attribute string, options func(ctx context.Context) ([]Option, error)) Field`
    - `panel.DateTime(label, attribute string) Field`
    - `.Required()`, `.Min(n int64)`, `.Max(n int64)`, `.Suffix(s string)`, `.Grouped()`, `.Unique()`, `.Searchable()`,
      `.HideFromIndex()`, `.HideFromDetail()`, `.HideFromForm()`
    - `type Option struct{ Value any; Label string }`
    - `DateTime` is hidden from forms implicitly.
  - `Field.Descriptor(ctx) (map[string]any, error)` emits the contract descriptor.
  - `Policy[M,U]` fields:
    - `ViewAny auth.Ability[U]`
    - `Create auth.Ability[U]`
    - `View func(*M) auth.Ability[U]`
    - `Update func(*M) auth.Ability[U]`
    - `Delete func(*M) auth.Ability[U]`
  - `Resource[M,U]` fields:
    - `Key string` (for example `"cars"`)
    - `Label string` (`"Cars"`)
    - `Name string` (singular, `"Car"`)
    - `Fields []Field`
    - `Policy`
    - `Scope func(ctx context.Context, as *U, query *model.Builder[M]) (*model.Builder[M], error)`
  - `type ResourceDefinition interface { Key() string }`, plus unexported methods; `Resource[M,U]` implements it.
  - `Options.Resources []ResourceDefinition`. `Register` returns `Validate()` errors and duplicate-key errors,
    so typos fail at boot.
  - `admin.Cars` declares these fields:
    - Year (number, required, min 1990, max 2100)
    - Make, Model (text, required, max 60, searchable)
    - VIN (text, required, max 17, unique, searchable)
    - License plate (text, required, max 12, unique, searchable)
    - Location (select of the admin's company's locations, or all locations for an admin without a company;
      required)
    - Color (text, max 30)
    - Mileage (number, min 0, suffix `mi`, grouped, required)
    - Fuel type (select gas/diesel/hybrid/ev, required)
    - Seats (number, min 1, max 9, required)
    - Status (text, hidden from form)
    - Updated (datetime, `updated_at`)
  - `admin.Cars` `Scope` limits a company admin to cars at their company's locations.
  - Policy rules:
    - `DeleteCar` denies with `This car has reservations and can't be deleted.` when any reservation exists.
    - `ViewAnyCar` and `CreateCar` allow admins.

- [ ] **Step 1: Write failing tests.**
  - `fields_test.go`:
    - `TestRegisterRejectsMisspelledField` (`Text("Plate","licence_plate")` fails `Register`)
    - `TestRegisterRejectsDuplicateKeys`
    - `TestDescriptorShapes`: a table checking the `Number(...).Min(0).Suffix("mi")` descriptor and the
      `DateTime` visibility of `{index: true, detail: true, form: false}`
  - `panel_resource_test.go`:
    - `TestNavigationListsCarsForAdmin`
    - `TestNavigationEmptyForNonAdmin`: render the Login page as a signed-in executive; navigation is `[]`
    - Port the plan-1 spike tests to `admin.Cars`, keeping their behaviour
- [ ] **Step 2: Run and confirm failure.** Commands: `go test ./... -count=1` in both modules. Expected: FAIL.
- [ ] **Step 3: Implement** the registry and fields. `Validate` now also checks that `Select` options aren't nil
  and that `Key` is non-empty and URL-safe (`^[a-z][a-z0-9-]*$`).
- [ ] **Step 4: Run and confirm success.** Commands: both modules `go test ./... -count=1` and `go vet ./...`.
  Expected: ok.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-go): resource registry, field declarations and navigation"`.

### Task 6: Go index and detail pages

**Files:**
- Create: `pulsar-go/pages.go` (index and show handlers), `laravel-go-test/tests/feature/panel_index_test.go`
- Modify: `pulsar-go/docs/resources.md` (search, paging, ordering, scoping)

**Interfaces:**
- Consumes: Task 5's `ResourceDefinition`, descriptors, `Scope` and Policy.
- Produces:
  - The `panel.index` and `panel.show` routes, with props exactly as in the Contract reference.
  - Values are encoded per component:
    - number: a JSON number
    - text and select: the stored value
    - datetime: the contract timestamp, formatted from the model's `time.Time` in UTC
  - Every page's JSON must validate against Task 1's schemas. The tests check this with a small Go helper that
    shells out to `node` with `ajv`, or with a Go JSON-schema library if the module already has one. Ledger which.

- [ ] **Step 1: Write failing tests** in `panel_index_test.go`. All requests are as the super admin
  `admin@fleet.test` unless a test names another user.
  - `TestIndexListsCarsNewestFirst`:
    - The first row id is 12.
    - `pagination == {page:1, per_page:25, total:12, last_page:1}`.
    - The fields exclude hidden ones.
  - `TestCompanyAdminSeesOnlyTheirCompanysCars`: sign in as `coordinator@acme.test`, the Acme admin (company 1). Every row's location
    belongs to Acme, and the total equals Acme's count.
  - `TestSearchMatchesPlate`: `?search=FLT-0001` gives exactly one row, id 1.
  - `TestSearchTreatsWildcardsLiterally`: `?search=%` gives 0 rows; `?search=_` gives 0 rows (Review Focus 5).
  - `TestPageParameterIsForgiving`:
    - `page=0`, `page=-3` and `page=abc` each give page 1 with 12 rows.
    - `page=999` gives `rows == []`, `page == 999` and a 200 (Review Focus 1).
  - `TestDetailShowsCar`:
    - `record.values.license_plate == "FLT-0001"` and `mileage == 8250`.
    - `updated_at` matches the timestamp pattern.
    - `can.delete` is false, because car 1 has reservations.
  - `TestDetailOfAnotherCompanysCarIsNotFound`: as the Acme admin, a non-Acme car gives 404.
  - `TestUnknownResourceIsNotFound`: `/admin/resources/planes` gives 404.
  - `TestIndexAndDetailMatchSchemas`: both pages' props validate.
- [ ] **Step 2: Run and confirm failure.** Command: `go test ./tests/feature -run 'Index|Search|Page|Detail|Unknown|Schemas' -count=1`.
  Expected: FAIL.
- [ ] **Step 3: Implement.**
  - Search ORs `WhereLike` over the searchable fields, escaping `%`, `_` and `\`.
  - Paging uses the framework paginator with `r.Page(25)` and clamps bad input to page 1.
  - Pulsar maps the result into its own `pagination` shape.
- [ ] **Step 4: Run and confirm success.** Command: `go test ./... -count=1`. Expected: ok.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-go): resource index with search and paging, and detail page"`.

### Task 7: Go create, edit and delete

**Files:**
- Create: `pulsar-go/forms.go` (create, store, edit, update and destroy handlers, plus field rules),
  `laravel-go-test/tests/feature/panel_form_test.go`
- Modify: `pulsar-go/resource.go`. `Update` reuses the new field rules. Add `Create` and `Delete` methods that
  mirror `Update`, for later tools.
- Modify: `pulsar-go/docs/resources.md` (validation rules, their messages, and delete policies)

**Interfaces:**
- Consumes: Tasks 5 and 6.
- Produces:
  - `Resource.Create(ctx, as *U, values map[string]any) (int64, error)`
  - `Resource.Delete(ctx, as *U, id int64) error`
  - Order of checks: authorize first (fixing plan 1's deferred minor), then validate, then write.
  - Validation runs, in order: type coercion (plan 1), required, min/max, select membership against the
    options for this user, then unique, excluding the record's own id on update.
  - A select value outside this user's options is a select error, never a write.

- [ ] **Step 1: Write failing tests** in `panel_form_test.go`:
  - `TestCreateFormDescribesFields`: mode `create`, `action == {method:"post", url:"/admin/resources/cars"}`,
    and the Location options are exactly the admin's visible locations.
  - `TestStoreCreatesCarAndRedirectsToIt`: a valid car → 302 to `/admin/resources/cars/13`, `flash.toast ==
    "Car created."`, and the row exists.
  - `TestStoreRequiresFields`: an empty post gives errors on year, make, model, vin, license_plate,
    location_id, mileage, fuel_type and seats, with the required messages exactly.
  - `TestStoreRejectsDuplicateVIN`: car 1's VIN gives `The vin has already been taken.` (Review Focus 2).
  - `TestUpdateKeepingOwnVINSucceeds`: PUT car 1 with its own VIN and a new color → 302, and the color is saved
    (Review Focus 2).
  - `TestStoreRejectsAnotherCompanysLocation`: as the Acme admin, a non-Acme `location_id` gives
    `The selected location is invalid.` and no row (Review Focus 3).
  - `TestUpdateRejectsOutOfRangeSeats`: `seats: 12` gives `The seats field must not be greater than 9.`
  - `TestEditFormPrefillsValues`: mode `edit`, `values.vin` equals car 1's VIN, and
    `action == {method:"put", url:"/admin/resources/cars/1"}`.
  - `TestDeleteCarWithoutReservations`: create a car through the factory, DELETE it → 302 to the index, flash
    `Car deleted.`, and the row is gone.
  - `TestDeleteCarWithReservationsRefused`: DELETE car 1 → 403 with the policy message, and the row remains
    (Review Focus 4).
  - `TestNonCompanyAdminCannotEditOtherCompanysCar`: PUT as the Acme admin to a non-Acme car → 404, unchanged.
  - `TestFormMatchesSchema`
- [ ] **Step 2: Run and confirm failure.** Command: `go test ./tests/feature -run 'Form|Store|Update|Edit|Delete' -count=1`.
  Expected: FAIL.
- [ ] **Step 3: Implement.** Use the messages from the Contract reference verbatim. Flash toasts read
  `{Name} created.`, `{Name} updated.` and `{Name} deleted.`
- [ ] **Step 4: Run and confirm success.** Commands: `go test ./... -count=1` in both modules, then the
  hand check below.
  - Start the app: `cd laravel-go-test && laravel migrate:fresh --seed && laravel serve`.
  - In a real browser, sign in at `/admin/login` and create, edit and delete a car.
  - Expected: no console errors, and each toast appears. If no browser tool is available, ledger that the check
    was skipped.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-go): create, edit and delete resources with server-side rules"`.

### Task 8: Start of the conformance suite

**Files:**
- Create in `conformance/`:
  - `package.json` (vitest, ajv and ajv-formats)
  - `scenarios.json`
  - `run.mjs`
  - `conformance.test.ts`
  - `README.md`
  - `.gitignore` (`captures/`)
- Create `laravel-go-test/tests/feature/conformance_test.go` and `laravel-rust-test/tests/conformance.rs`.

**Interfaces:**
- Consumes: Task 1's schemas, plus Tasks 3, 4, 6 and 7.
- Produces:
  - A scenario has the form
    `{name, method, path, as: email|null, inertia: bool, form?: object, languages: ["go"] | ["go","rust"], schema?: string}`.
  - Each backend test reads `../conformance/scenarios.json`, runs every scenario that lists its language
    against the seeded fleet, and writes `{status, location, component, props}` to
    `$PANEL_CAPTURE_DIR/<lang>/<name>.json`.
    - `location` is the redirect target or null.
    - `props` has `errors` and `flash` included.
    - With `PANEL_CAPTURE_DIR` unset, the test writes to its temp dir and only asserts that every scenario ran.
  - `run.mjs` sets `PANEL_CAPTURE_DIR=conformance/captures`, runs
    `go test ./tests/feature -run TestConformance -count=1` and
    `cargo test --test conformance`, then runs vitest.
  - The vitest suite checks two things:
    - Every capture with a `schema` validates.
    - For scenarios in both languages, the Go and Rust captures are deep-equal after parsing.

- [ ] **Step 1: Write the scenarios and the failing test.**
  - The scenarios:
    - `login-page`, `guest-redirect`, `wrong-password`, `non-admin-forbidden` and `admin-dashboard`, in both
      languages
    - `cars-index`, `cars-search`, `car-detail`, `car-create-form`, `car-store-invalid` and `car-edit-form`, in
      Go only
  - `conformance.test.ts` fails when the captures are missing.
- [ ] **Step 2: Run and confirm failure.** Command: `cd conformance && npm install && npx vitest run`. Expected:
  FAIL (no captures).
- [ ] **Step 3: Implement the two capture tests and `run.mjs`.**
- [ ] **Step 4: Run and confirm success.** Command: `node conformance/run.mjs`.
  - Expected: every schema check passes, and the five shared scenarios are identical in Go and Rust.
  - Any difference is a bug in whichever language departs from the Contract reference. Fix it there with a
    failing test in that language first.
- [ ] **Step 5: Run every suite.** Commands:
  - `go test ./...` in both Go modules
  - `cargo test` in both Rust crates
  - `npm test` in `pulsar-ui`
  - `node conformance/run.mjs`

  Expected: all green.
- [ ] **Step 6: Commit.** `git commit -m "test(conformance): scenario captures from both apps checked against the contract"`.

### Task 9: Agent skill for building Pulsar panels

**Files:**
- Create in `pulsar-go/`:
  - `skills/building-pulsar-panels/SKILL.md`
  - `skills/building-pulsar-panels/scripts/docs-path.sh`
  - `skills.go` (the `panel:skills` command, with the skill embedded)
  - `skills_test.go`
- Create in `pulsar-rust/`:
  - `skills/building-pulsar-panels/SKILL.md`
  - `skills/building-pulsar-panels/scripts/docs-path.mjs`
  - `src/skills.rs` (the `panel:skills` command, with the skill embedded via `include_str!`)
- Create the Rust test: `laravel-rust-test/tests/panel_skills.rs`
- Run `laravel panel:skills` in both demo apps and commit what it writes.

**Interfaces:**
- Consumes: the package docs from Tasks 4, 5, 6 and 7.
- Produces:
  - The SKILL.md frontmatter:
    - `name: building-pulsar-panels`
    - `description: Builds Pulsar admin panels (resources, fields, policies, login) in this Laravel for Go app using the installed Pulsar version's docs. Use when adding or changing anything under the admin panel.` (the Rust copy says "Laravel for Rust")
  - The body, in the framework skills' format:
    1. Run `docs-path` and read the docs before using any Pulsar API.
    2. A topic → guide table.
    3. Conventions: declare fields explicitly; every resource has a policy; tenant scoping goes in `Scope`; never
       bypass the panel's validation from custom code.
    4. How to verify: the app's feature tests, plus the smoke script pattern (sign in, load `{prefix}`).
  - `docs-path`:
    - Go: `go list -m -f '{{.Dir}}/docs' panel.local/panel`
    - Rust: `cargo metadata --format-version 1` to find the `panel` package's `manifest_path` directory, plus
      `/docs`
  - `panel:skills`:
    - It writes `.agents/skills/building-pulsar-panels/` (SKILL.md and the script, executable).
    - It adds `- \`building-pulsar-panels\` — Building Pulsar admin panels: resources, fields, policies, login.`
      to the Skills list in `AGENTS.md`, if the line is missing.
    - It prints the path it wrote.

- [ ] **Step 1: Write failing tests.**
  - Go `skills_test.go`:
    - `TestSkillGuideTableNamesRealDocs`: every `.md` named in SKILL.md exists in `pulsar-go/docs/`.
    - `TestSkillsCommandWritesSkillAndAgentsLine`: in a temp app dir with a minimal `AGENTS.md` that has a
      `## Skills` list, run the command → the skill files exist, the script is executable, and `AGENTS.md`
      contains the line once.
    - `TestSkillsCommandIsIdempotent`: run it twice → the line appears once, and SKILL.md equals the embedded
      copy.
  - Rust `panel_skills.rs`: the same three tests, against `pulsar-rust/docs/`.
  - In both apps: `docs-path` prints a directory containing `installation.md`.
- [ ] **Step 2: Run and confirm failure.** Commands: `cd pulsar-go && go test ./... -run Skill -count=1` and
  `cd laravel-rust-test && cargo test --test panel_skills`. Expected: FAIL.
- [ ] **Step 3: Implement** the skills and both commands, then run `laravel panel:skills` in each demo app.
- [ ] **Step 4: Run and confirm success.** Run every suite, then `node scripts/smoke.mjs`. Expected: all green.
  Check that `.agents/skills/building-pulsar-panels/scripts/docs-path.sh` in `laravel-go-test` prints
  `.../pulsar-go/docs` (the `replace` directive resolves to the local package).
- [ ] **Step 5: Commit.** `git commit -m "feat: building-pulsar-panels agent skill and panel:skills command"`.
