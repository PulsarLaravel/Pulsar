# Plan 4a: Relationships and Simple Fields Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Pulsar resources link to each other, as in Nova. Five relation and display pieces arrive in both packages,
the UI and the contract:
- BelongsTo, with titles, links, scoped options and scoped validation.
- HasMany and MorphMany as embedded, searchable, pageable indexes on the detail page.
- A display-only MorphTo.
- Badge, Color and Decimal fields.
- A title for every resource.

**Architecture:**
- **Relation fields point at other resources:** by key in Go, resolved and checked at boot; by type in Rust.
  Everything a relation shows or accepts goes through the related resource's own `Scope` and policies.
- **HasMany and MorphMany are deferred Inertia props on the detail page** (`relations.<attribute>`), using the
  index page's row builder. Search and paging are partial reloads with per-relation query params.
- **Each feature lands in order:** contract first, then Go, Rust and UI, in that order. Conformance closes each
  piece.

**Tech Stack:**
- Go: Laravel Go v0.2.0 (`go.laravel.com`)
- Rust: Laravel Rust 0.2.0 (`laravel-rust`)
- Database: SQLite
- Front end: React 19, TypeScript, shadcn/ui, `@inertiajs/react` ^3.11 (`<Deferred>`, `router.reload({ only })`),
  Vitest
- Schema tooling: `ajv` and `json-schema-to-typescript`

**Spec:** `docs/superpowers/specs/2026-12-04-plan-4a-relationships-design.md` (approved 2026-12-04). Read it with the
main spec, `docs/superpowers/specs/2026-12-04-pulsar-design.md`.

## Global Constraints

- **Framework APIs.** The bundled docs are the source of truth:
  - Go: `/Users/karlm/go/pkg/mod/go.laravel.com@v0.2.0/docs`
  - Rust: `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-0.2.0/docs`

  Relationships are in `model-relationships.md`, deferred props in `inertia.md`, and query listening in
  `database.md`.
- **The packages are the product.** Demo changes are limited to the table in the spec's "Demo" section.
- **Naming.** Code says `panel`, never "Pulsar". Pulsar appears only in docs and folder names.
- **Tenant safety.** Every relation read, option list, title and validation goes through the related resource's
  `Scope`. A link (`href`) appears only when that resource's `View` policy allows it.
- **Contract shapes, verbatim from the spec:**
  - Related value: `{ "id": 1, "title": "Acme O'Hare Garage", "href": "/admin/resources/locations/1" }`.
  - Out of scope: `{ "id": 1, "title": null, "href": null }`.
  - Morph value: `{ "type": "car", "id": 4, "title": ..., "href": ... }`.
  - Decimal values are strings (`"4.92"`).
  - Colors are lowercase `#rrggbb`.
  - Relation pages hold **10** rows. The index page stays at 25.
- **Messages, verbatim:**
  - `"The selected :attribute is invalid."` (`selected`)
  - `"The :attribute field must be a hex color like #1e3a8a."` (`color`)
  - `"The :attribute field must be a decimal number."` (`type`)
  - `"The :attribute field may have at most :places decimal places."` (`places`)
- **Code style:**
  - No comments in code; a hook enforces this.
  - No single-letter names, except Go's `t` and `fake`.
  - Inline single-use variables.
  - Ternaries split across lines.
  - Guard clauses, not nesting.
- **Docs ship with the package.** A task that adds a user-facing API updates `pulsar-go/docs/resources.md` or
  `pulsar-rust/docs/resources.md`, and the skill's field list in `pulsar-{go,rust}/skills/building-pulsar-panels/SKILL.md`.
- **Bootable after every task.** `node scripts/smoke.mjs` passes before a task's commit.
- **UI bundle.** A task that changes `pulsar-ui` ends with `npm run build` in `pulsar-ui`, which syncs
  `pulsar-go/dist` and `pulsar-rust/dist`. Commit the dist.
- **Git.** One commit per task on the current branch. Nothing is pushed. Never `cargo clean` without
  `--workspace`.

## Review Focus

1. **A form posts a BelongsTo id the user can't see** (another company's location, or a deleted one). Expected: a 422
   with `"The selected location is invalid."`, never a saved record. Tests in Tasks 5 and 6.
2. **The related record falls outside the viewer's scope.** Seeded data can't produce this, so the tests create
   it. Expected: `{id, title: null, href: null}`, and the UI shows `#id`. No title leaks. Tests in Tasks 5, 6
   and 7.
3. **Garbage relation params** (`cars_page=abc`, `cars_page=0`, `cars_page=999`, `cars_search=%`). Expected: page 1
   or an empty last page, and literal matching, never a 500. Tests in Tasks 8 and 9.
4. **The create-from-parent link is tampered with** (`?via=locations&via_id=4` for a Globex location, typed by an Acme
   coordinator). Expected: the field isn't pre-filled, and saving that id is still refused. Tests in Tasks 8 and 9.
5. **Decimal and color edge input** (`"4.925"` with 2 places, `"4,9"`, `"5.01"` over max 5, `"#FFF"`, `"blue"`).
   Expected: 422s with the exact messages above. Uppercase `#1E3A8A` is stored as `#1e3a8a`. Tests in Tasks 2
   and 3.

---

### Task 1: Contract for the new fields, relations and titles

**Files:**
- Modify: `docs/protocol/field.schema.json`, `docs/protocol/resource-detail.schema.json`, `docs/protocol/README.md`
- Modify: `docs/protocol/examples/Panel-ResourceDetail.json`, `docs/protocol/examples/Panel-ResourceIndex.json`,
  `docs/protocol/examples/Panel-ResourceForm.json`
- Modify (generated): `pulsar-ui/src/protocol.ts` via `npm run protocol:types`
- Test: `pulsar-ui/src/protocol.test.ts`

**Interfaces:**
- Produces, in `field.schema.json`:
  - `component` enum gains `belongs_to`, `has_many`, `morph_to`, `morph_many`, `badge`, `color`, `decimal`.
  - New optional descriptor properties:
    - `resource` (string, a resource key)
    - `locked` (boolean)
    - `types` (array of `MorphTypeOption` `{value: string, resource: string, label: string}`)
    - `map` (object, string → `"success"|"info"|"warning"|"danger"|"neutral"`)
    - `places` (integer ≥ 0)
  - `min`/`max` become `number | string`.
  - `$defs.relatedValue` titled `RelatedValue` (`{id: integer, title: string|null, href: string|null}`, all
    required).
  - `$defs.morphValue` titled `MorphValue` (adds `type: string`).
  - `$defs.value` also accepts either of those.
  - `$defs.relationIndex` titled `RelationIndex`:
    - `resource`, `fields`, `rows`, `pagination` and `search`, with the same shapes as `resource-index`
    - `create_href`: string or null
- Produces, in `resource-detail.schema.json`: `record.title` (string, required), and optional top-level
  `relations` (object of `RelationIndex`).
- Produces, in TS: `FieldDescriptor['component']` union, plus `RelatedValue`, `MorphValue`, `RelationIndex` and
  `MorphTypeOption` types.

- [ ] **Step 1: Write failing tests.** In `protocol.test.ts`, add:
  - `the detail example carries a title and a cars relation`: the example validates against `resource-detail`,
    `record.title === "Acme O'Hare Garage"`, and `relations.cars.rows.length === 2`.
  - `a related value outside scope validates`: `{id: 1, title: null, href: null}` passes as a `FieldValue`.
  - `a decimal value is a string`: the index example row's `rating` is `"4.92"`.
- [ ] **Step 2: Run and confirm failure.** `cd pulsar-ui && npx vitest run src/protocol.test.ts`. Expected: FAIL.
- [ ] **Step 3: Update the schemas and examples, then regenerate the types.**
  - Detail example: Location 1 (`Acme O'Hare Garage`, company `{id: 1, title: "Acme Holdings", href:
    "/admin/resources/companies/1"}`), with a `cars` relation holding cars 1 and 2. It has no back-pointing
    `location_id` column, and its `create_href` is `"/admin/resources/cars/new?via=locations&via_id=1"`.
  - Index example: Drivers, with a `rating` decimal, a `status` badge and a `location_id` BelongsTo value.
  - Form example: one locked BelongsTo.
  - Run `npm run protocol:types`.
  - README: a short section per new component, giving its value shape.
- [ ] **Step 4: Run and confirm success.** `npx vitest run && npx tsc --noEmit`. Expected: PASS. Existing pages
  still type-check. Where a field component's `value` prop type widens, narrow it locally in that component.
- [ ] **Step 5: Commit.** `git commit -m "feat(protocol): relation, badge, color and decimal fields; record titles"`.

### Task 2: Go titles plus Badge, Color and Decimal

**Files:**
- Modify: `pulsar-go/fields.go`, `pulsar-go/resource.go`, `pulsar-go/pages.go`
- Modify: `pulsar-go/docs/resources.md`, `pulsar-go/skills/building-pulsar-panels/SKILL.md`
- Modify: `pulsar-go-demo/admin/cars.go`, `pulsar-go-demo/admin/drivers.go`
- Test: `pulsar-go/fields_test.go`, `pulsar-go-demo/tests/feature/panel_fields_test.go` (create)

**Interfaces:**
- Produces:
  - `Resource[M, U].Title func(M) string`, defaulting to `"{Name} #{id}"`.
  - `func (res Resource[M, U]) title(record M) string`.
  - The detail payload gains `record.title`.
- Produces:
  - `func Badge(label, attribute string) Field` and `func (f Field) Map(variants map[string]string) Field`.
    Badges are hidden from forms by default.
  - `func Color(label, attribute string) Field`.
  - `func Decimal(label, attribute string) Field`, `func (f Field) Places(places int) Field`,
    `func (f Field) MinDecimal(min string) Field` and `func (f Field) MaxDecimal(max string) Field`.
- Produces: `encodeValue` turns `numeric.Decimal` into its string, keeping the declared places.

- [ ] **Step 1: Write failing tests.**
  - `fields_test.go`:
    - `TestBadgeDescriptorCarriesItsMap` (component `badge`, `map["out"] == "info"`, `visibility.form == false`)
    - `TestColorRejectsAnythingButSixDigitHex`: `"#FFF"`, `"blue"` and `"#12345g"` give the color message, and
      `"#1E3A8A"` normalises to `"#1e3a8a"`.
    - `TestDecimalChecksPlacesAndBounds`, with places 2, min `"0"`, max `"5"`:
      - `"4.925"` → `"The rating field may have at most 2 decimal places."`
      - `"4,9"` → `"The rating field must be a decimal number."`
      - `"5.01"` → `"The rating field must not be greater than 5."` (reuse the existing max wording in
        `boundsMessage`)
      - `"4.90"` passes
  - `panel_fields_test.go`:
    - `TestCarDetailShowsTitleBadgeAndColor`: car 1 has `record.title == "2026 Mercedes-Benz S-Class · FLT-0001"`,
      `values.status == "available"` and `values.color == "#111111"`.
    - `TestDriverRatingIsADecimalString`: driver 1's detail has `values.rating == "4.92"`.
    - `TestDriverRatingIsValidated`: a PUT with `rating: "4.925"` gets a 422 with the places message.
    - `TestCarColorIsStoredLowercase`: a PUT with `color: "#1E3A8A"` stores `#1e3a8a`.
- [ ] **Step 2: Run and confirm failure.** `cd pulsar-go && go test ./... -count=1` and
  `cd pulsar-go-demo && go test ./tests/feature -run 'Title|Badge|Decimal|Rating|Color' -count=1`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - Color and decimal validation hook into the existing write path in `resource.go`, next to `convert`. A decimal
    is parsed with `numeric` and accepts a JSON string or number. Places count the digits after `.` in the
    submitted text.
    Decimal bounds compare numerically. Keep decimals out of `boundsMessage`'s string branch, which checks
    *length* (`"must not be longer than :max characters"`) and would treat `"5.01"` as four characters.
  - Demo:
    - Cars: `Title` as above, Color → `panel.Color`, and Status →
      `panel.Badge(...).Map({"available": "success", "out": "info", "maintenance": "warning"})`.
    - Drivers: `Title` = name, Rating → `panel.Decimal("Rating", "rating").Places(2).MinDecimal("0").MaxDecimal("5")`,
      and Status → `Badge` with `{"active": "success", "inactive": "neutral"}`.
  - Docs and the skill: list the new constructors.
- [ ] **Step 4: Run and confirm success.** `go test ./... -count=1` in both modules, `go vet ./...`,
  `node scripts/smoke.mjs`. Expected: all green.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-go): record titles, badge, color and decimal fields"`.

### Task 3: Rust titles plus Badge, Color and Decimal

**Files:**
- Modify: `pulsar-rust/src/field.rs`, `pulsar-rust/src/resource.rs`
- Modify: `pulsar-rust/docs/resources.md`, `pulsar-rust/skills/building-pulsar-panels/SKILL.md`
- Modify: `pulsar-rust-demo/src/admin/cars.rs`, `pulsar-rust-demo/src/admin/drivers.rs`
- Test: `pulsar-rust-demo/tests/panel_fields.rs` (create)

**Interfaces:**
- Produces: `Resource::title(record: &Self::Model) -> String`, a provided method defaulting to
  `format!("{} #{}", Self::NAME, Self::record_id(record))`. The detail payload gains `record.title`.
- Produces:
  - `Field::badge(label, Column<M, String>)` and `.map<const N: usize>([(&'static str, &'static str); N])`
  - `Field::color(label, Column<M, String>)`
  - `Field::decimal(label, Column<M, Decimal>)`, `.places(u32)`, `.min_decimal(&'static str)` and
    `.max_decimal(&'static str)`
- Message helpers: `color_message()` and `places_message()`, matching Go's wording.

- [ ] **Step 1: Write failing tests.** `panel_fields.rs` mirrors every test in Task 2's demo file, with the same
  names in snake_case, the same values and the same messages. It also covers Task 2's unit cases (`"#FFF"`,
  `"blue"`, `"4,9"`, `"5.01"`) through the HTTP API with `assert_invalid_messages`.
- [ ] **Step 2: Run and confirm failure.** `cd pulsar-rust-demo && cargo test --test panel_fields`. Expected: FAIL
  (compile errors).
- [ ] **Step 3: Implement**, then make the same demo changes as Task 2, and update the docs and skill.
- [ ] **Step 4: Run and confirm success.**
  - `cargo test` in `pulsar-rust` and `pulsar-rust-demo`
  - `cargo clippy --all-targets` (no warnings)
  - `cargo fmt`
  - `node conformance/run.mjs`, then `node scripts/smoke.mjs`

  Expected: all green.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-rust): record titles, badge, color and decimal fields"`.

### Task 4: UI for titles, Badge, Color and Decimal

**Files:**
- Create: `pulsar-ui/src/fields/BadgeField.tsx`, `ColorField.tsx`, `DecimalField.tsx`, each with a `.test.tsx`
- Create: `pulsar-ui/src/components/ui/badge.tsx` (shadcn)
- Modify: `pulsar-ui/src/fields/index.ts`, `pulsar-ui/src/pages/Panel/ResourceDetail.tsx`,
  `ResourceDetail.test.tsx`

**Interfaces:**
- Consumes: Task 1's types.
- Produces: `fields.badge`, `fields.color` and `fields.decimal`, each `{ Index, Detail, Form? }` like the existing
  fields. Badge has no Form.

- [ ] **Step 1: Write failing tests.**
  - **Badge:** `"out"` with map `{out: "info"}` renders text `Out`, the badge text being the value with its first
    letter capitalized, and `data-variant="info"`. An unmapped value gets `data-variant="neutral"`.
  - **Color:** Detail shows the text `#111111` beside a swatch with `style.backgroundColor` `rgb(17, 17, 17)`.
    The form has a `type="color"` input and a text input, both named `color`. Typing `#1e3a8a` in the text input
    updates the color input.
  - **Decimal:** Index shows `4.92`. The form is a text input with `inputMode="decimal"` that submits the string
    unchanged.
  - **Detail:** the page heading is `record.title` (`Acme O'Hare Garage` from the example), not `Location 1`.
- [ ] **Step 2: Run and confirm failure.** `cd pulsar-ui && npx vitest run`. Expected: FAIL.
- [ ] **Step 3: Implement.** Add `badge` with `npx shadcn@latest add badge`, then map the five variants to its
  styles (success = green, info = blue, warning = amber, danger = destructive, neutral = secondary).
- [ ] **Step 4: Run and confirm success.**
  - `npx vitest run`
  - `npm run build` (this also syncs dist)
  - `node scripts/smoke.mjs`
  - a hand check with `node scripts/smoke.mjs --serve`: open `/admin/resources/cars/1` on both ports and see the
    badge and swatch

  Expected: all green.
- [ ] **Step 5: Commit** `pulsar-ui`, `pulsar-go/dist` and `pulsar-rust/dist`:
  `git commit -m "feat(pulsar-ui): badge, color and decimal fields; record titles on detail"`.

### Task 5: Go BelongsTo, plus the Companies and Locations resources

**Files:**
- Create: `pulsar-go/relations.go` (BelongsTo and, later, the other relation fields' shared helpers)
- Modify: `pulsar-go/registry.go`, `pulsar-go/panel.go`, `pulsar-go/fields.go`, `pulsar-go/resource.go`,
  `pulsar-go/pages.go`
- Modify: `pulsar-go/docs/resources.md`, the skill
- Create: `pulsar-go-demo/admin/companies.go`, `pulsar-go-demo/policies/company.go`,
  `pulsar-go-demo/policies/location.go`
- Modify: `pulsar-go-demo/admin/locations.go` (becomes the Locations resource; `locationOptions` is deleted),
  `admin/cars.go`, `admin/drivers.go`, `bootstrap/app.go`
- Test: `pulsar-go/relations_test.go` (create), `pulsar-go-demo/tests/feature/panel_belongs_to_test.go` (create),
  and `panel_resource_test.go` (navigation now lists Cars, Companies, Drivers and Locations, in registration
  order)

**Interfaces:**
- Produces:
  - `func BelongsTo(label, attribute, resourceKey string) Field`.
  - Boot errors from `validateResources`:
    - `panel: field "location_id" on "cars" belongs to unknown resource "locaitons"`
    - `panel: field "location_id" on "cars" belongs to "locations", whose user type differs`
- Produces, unexported:
  - `withRegistry(ctx, registry) context.Context` and `registryFrom(ctx) registry`, where
    `registry map[string]ResourceDefinition` is installed by the panel middleware for every panel request.
  - New `ResourceDefinition` methods:
    - `titles(ctx, ids []int64) (map[int64]string, error)`: scoped, one query.
    - `inScope(ctx, id int64) (bool, error)`.
    - Package function `relatedValue(id int64, titles map[int64]string, viewable map[int64]bool, href string)
      map[string]any`, the only place the related-value shape is built.
    - `options(ctx) ([]Option, error)`: scoped, ordered by title.
    - `canView(ctx, id int64) (bool, error)`.
    - `userType() reflect.Type`.
- Behaviour:
  - Index rows and the detail record map each BelongsTo column to a related value.
  - The form value stays the raw id.
  - The descriptor carries `resource` and, on forms, `options`.

- [ ] **Step 1: Write failing tests.**
  - `relations_test.go`: `TestUnknownRelatedResourceFailsBoot` and `TestRelatedResourceWithAnotherUserTypeFailsBoot`
    assert the exact errors above.
  - `relations_internal_test.go`: `TestRelatedValueOutsideScopeHasNoTitleOrLink`.
    `relatedValue(1, map[int64]string{}, map[int64]bool{}, "/admin/resources/locations/1")` returns
    `{"id": 1, "title": nil, "href": nil}`. With the title present but not viewable, it returns the title and a nil
    href. Consistent tenant scopes make this case unreachable with seeded data, so it is tested at the unit.
  - `panel_belongs_to_test.go`:
    - `TestCarIndexShowsLocationTitleAndLink`: car 1's `location_id` value is
      `{"id": 1, "title": "Acme O'Hare Garage", "href": "/admin/resources/locations/1"}`.
    - `TestBelongsToTitlesLoadInOneQueryPerField`. Create 30 extra cars across locations 1–3 and count queries
      with a `QueryListener` passed through `laraveltest.New(t, opts, ...)` (build `opts` from
      `bootstrap.Options()`). Compare page 1 of `/admin/resources/cars` with a copy whose `location_id` field is
      a plain `panel.Number`: the difference is exactly 1.
      - `TestCarFormOffersOnlyTheCoordinatorsLocations`: a coordinator's form options are locations 1–3, ordered
      by name: `Acme JFK Garage`, `Acme Loop Garage`, `Acme O'Hare Garage`.
    - `TestStoreRefusesALocationOutsideScope`: a coordinator posting `location_id: 4` gets
      `"The selected location is invalid."`. So does a super admin posting `location_id: 999`.
    - `TestLocationDetailShowsItsCompany` (`"Acme Holdings"`) and `TestCompanyAdminSeesOnlyTheirCompany`
      (company 2's detail is a 404 for the Acme coordinator).
- [ ] **Step 2: Run and confirm failure.** `go test ./... -count=1` in both modules. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - `allowsOption` for a BelongsTo calls the target's `inScope`.
  - `index` and `show` collect the ids per BelongsTo field and call `titles` once per field.
  - `href` uses `canView`, which loads the record through the target's scope and checks its `View` policy; batch
    it with the titles query.
  - Demo:
    - Companies: title = name. Super admin: all abilities. Company admin: view and update their own company only,
      no create, no delete. Scope = their company.
    - Locations: title = name. `BelongsTo("Company", "company_id", "companies")`. View, update and delete follow
      Cars' tenant rules, checked via `company_id`. **Create is for super admins only**: company admins can't add
      garages. Task 8 relies on this.
    - Cars and Drivers: `BelongsTo("Location", "location_id", "locations")`.
    - Registration order: Cars, Companies, Drivers, Locations.
  - Docs and the skill.
- [ ] **Step 4: Run and confirm success.** Both modules' tests, `go vet`, conformance, smoke. Expected: green.
  Existing Cars conformance captures change: `location_id` is now an object. Regenerate the captures and confirm
  the diff only shows that.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-go): BelongsTo fields with scoped options, titles and links"`.

### Task 6: Rust BelongsTo, plus the Companies and Locations resources

**Files:**
- Create: `pulsar-rust/src/relations.rs`
- Modify: `pulsar-rust/src/field.rs`, `pulsar-rust/src/resource.rs`, `pulsar-rust/src/lib.rs`
- Modify: the docs and skill
- Create: `pulsar-rust-demo/src/admin/companies.rs`, `pulsar-rust-demo/src/policies/company.rs`,
  `pulsar-rust-demo/src/policies/location.rs`
- Modify: `pulsar-rust-demo/src/admin/locations.rs` (becomes `LocationsResource`; `location_options` is deleted),
  `cars.rs`, `drivers.rs`, `mod.rs`, `src/app.rs`
- Test: `pulsar-rust-demo/tests/panel_belongs_to.rs` (create), plus the `panel_index.rs` navigation test

**Interfaces:**
- Produces:
  - `Field::belongs_to::<R: Resource<User = U>>(label: &'static str, column: Column<M, u64>) -> Self`.
  - Internally, the field holds boxed closures that call these generic helpers for `R`:
    - `related_titles::<R>(user, ids) -> laravel::Result<HashMap<u64, String>>`
    - `in_scope::<R>(user, id) -> laravel::Result<bool>`
    - `scoped_options::<R>(user) -> laravel::Result<Vec<SelectOption>>`
    - `viewable::<R>(user, ids) -> laravel::Result<HashSet<u64>>`
- Same payloads as Task 5.

- [ ] **Step 1: Write failing tests.** `panel_belongs_to.rs` mirrors every demo test in Task 5, with the same values.
  The out-of-scope case is a `#[cfg(test)]` unit test of `related_value(id, &titles, &viewable, href)` in
  `relations.rs`, with the same expectations as Go's.
  It counts queries with `db::listen` (see `database.md`, "Listening for queries"). Rust's compile-time checks
  replace Task 5's boot-error unit tests, so add no runtime test for those.
- [ ] **Step 2: Run and confirm failure.** `cargo test --test panel_belongs_to`. Expected: FAIL.
- [ ] **Step 3: Implement**, then make the same demo changes as Task 5, and update the docs and skill.
- [ ] **Step 4: Run and confirm success.** Both crates' tests, clippy, fmt, `node conformance/run.mjs` (Go and
  Rust captures must now agree), smoke. Expected: green.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-rust): BelongsTo fields with scoped options, titles and links"`.

### Task 7: UI BelongsTo

**Files:**
- Create: `pulsar-ui/src/fields/BelongsToField.tsx`, `BelongsToField.test.tsx`
- Modify: `pulsar-ui/src/fields/index.ts`

**Interfaces:**
- Consumes: `RelatedValue` and the descriptor's `options` and `locked` from Task 1.
- Produces: `fields.belongs_to` `{ Index, Detail, Form }`.

- [ ] **Step 1: Write failing tests.**
  - With an `href`, Index renders a link with text `Acme O'Hare Garage` and that href.
  - `{id: 1, title: null, href: null}` renders plain text `#1`.
  - The form renders the native select with the options and the current id selected.
  - With `locked: true`, the form renders the option's label as text plus `<input type="hidden" name="location_id"
    value="1">`, and no select.
- [ ] **Step 2: Run and confirm failure.** `npx vitest run src/fields/BelongsToField.test.tsx`. Expected: FAIL.
- [ ] **Step 3: Implement.** Reuse `SelectField`'s form markup rather than copying it.
- [ ] **Step 4: Run and confirm success.** `npx vitest run`, `npm run build`, smoke, and a hand check of the Cars
  index on both ports. Expected: green, with locations shown as links.
- [ ] **Step 5: Commit** the UI and dist: `git commit -m "feat(pulsar-ui): BelongsTo field"`.

### Task 8: Go HasMany, embedded on the detail page

**Files:**
- Modify: `pulsar-go/relations.go`, `pulsar-go/fields.go`, `pulsar-go/pages.go`, `pulsar-go/registry.go`
- Modify: the docs and skill
- Modify: `pulsar-go-demo/admin/locations.go`, `admin/companies.go`
- Test: `pulsar-go/relations_test.go`, `pulsar-go-demo/tests/feature/panel_has_many_test.go` (create)

**Interfaces:**
- Produces:
  - `func HasMany(label, attribute, resourceKey, foreignKey string) Field`. It is visible on detail only.
  - Boot error: `panel: field "cars" on "locations" needs a BelongsTo on "cars"."location_id" pointing back at
    "locations"`.
  - A new `ResourceDefinition` method, `relationIndex(ctx, foreignKey string, parentID int64, search string, page
    pagination.Page, viaKey string) (map[string]any, error)`. It returns the spec's `relationIndex` payload, built
    with the existing row builder, scoped, 10 per page, and without the back-pointing field.
  - The detail handler adds `relations[<attribute>] = inertia.Defer(...)` per HasMany. It reads
    `<attribute>_search` and `<attribute>_page` with the same forgiving page parsing as the index.
  - The create form honours `?via=<key>&via_id=<id>`. When the user's form has a BelongsTo whose `resource` is
    `<key>` and `via_id` is in that resource's scope, it pre-fills the value and sets `locked: true` in that
    descriptor. Otherwise it ignores both params.

- [ ] **Step 1: Write failing tests.**
  - `relations_test.go`: `TestHasManyWithoutBackPointingBelongsToFailsBoot` (exact error above).
  - `panel_has_many_test.go`, where each relation request is a partial reload with `X-Inertia-Partial-Data:
    relations.cars` and `X-Inertia-Partial-Component: Panel/ResourceDetail`:
    - `TestLocationDetailDefersItsRelations`: the first visit to `/admin/resources/locations/1` has no
      `relations` prop and lists `relations.cars`, `relations.drivers` in the page's `deferredProps`.
    - `TestLocationCarsRelationListsItsCars`: the partial reload returns cars 2 and 1, newest first; `fields` has
      no `location_id`; `create_href == "/admin/resources/cars/new?via=locations&via_id=1"`.
    - `TestRelationSearchAndPaging`. Create 12 more cars at location 1: `cars_page=2` returns 4 rows, with
      `last_page == 2` and `per_page == 10`. `cars_search=FLT-0002` returns only car 2. `cars_page=abc`, `0` and
      `999` never 500. `cars_search=%` matches nothing.
    - `TestRelationHidesCreateWhenNotAllowed`: on company 1's detail, the `locations` relation has
      `create_href == "/admin/resources/locations/new?via=companies&via_id=1"` for the super admin, and `null` for
      the Acme coordinator, because only super admins create locations.
    - `TestCreateFromParentLocksTheLocation`: `/admin/resources/cars/new?via=locations&via_id=1` has
      `values.location_id == 1` and the `location_id` descriptor has `locked: true`.
    - `TestTamperedViaIsIgnored`: the coordinator opening `...?via=locations&via_id=4` gets no pre-fill and no
      `locked`. Posting `location_id: 4` still gets a 422.
- [ ] **Step 2: Run and confirm failure.** Expected: FAIL.
- [ ] **Step 3: Implement.** Demo: Locations gets `HasMany("Cars", "cars", "cars", "location_id")` and
  `HasMany("Drivers", "drivers", "drivers", "location_id")`. Companies gets
  `HasMany("Locations", "locations", "locations", "company_id")`. Then the docs and skill.
- [ ] **Step 4: Run and confirm success.** Both modules, vet, conformance, smoke. Expected: green.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-go): HasMany relations embedded on the detail page"`.

### Task 9: Rust HasMany

**Files:**
- Modify: `pulsar-rust/src/relations.rs`, `field.rs`, `resource.rs`, `pages.rs`
- Modify: the docs and skill
- Modify: the demo's `locations.rs` and `companies.rs`
- Test: `pulsar-rust-demo/tests/panel_has_many.rs` (create)

**Interfaces:**
- Produces: `Field::has_many::<R: Resource<User = U>>(label: &'static str, back: Column<R::Model, u64>) -> Self`.
  The attribute is `R::KEY`.
- The `PanelServiceProvider` checks at boot that `R::fields()` holds a BelongsTo on `back` targeting the parent's
  key, with the same error text as Go.
- Deferred props use `inertia::defer`.
- The payloads, params and via handling match Task 8.

- [ ] **Step 1: Write failing tests.** `panel_has_many.rs` mirrors Task 8's demo tests, with the same values.
- [ ] **Step 2: Run and confirm failure.** Expected: FAIL.
- [ ] **Step 3: Implement**, then the demo changes, docs and skill.
- [ ] **Step 4: Run and confirm success.** Both crates, clippy, fmt, conformance, smoke. Expected: green.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-rust): HasMany relations embedded on the detail page"`.

### Task 10: UI relation cards

**Files:**
- Create: `pulsar-ui/src/components/RelationCard.tsx`, `RelationCard.test.tsx`
- Create: `pulsar-ui/src/components/ResourceTable.tsx`, extracted from `ResourceIndex.tsx` with its pagination, so
  the index and relation cards share it
- Modify: `pulsar-ui/src/pages/Panel/ResourceIndex.tsx`, `ResourceDetail.tsx`, `ResourceDetail.test.tsx`

**Interfaces:**
- Consumes: `RelationIndex` and the detail fields of component `has_many` or `morph_many`.
- Produces:
  - `ResourceTable({ panelPath, resource, fields, rows, pagination, onPage })`.
  - `RelationCard({ attribute, label, relation })`.
  - `ResourceDetail` renders one `<Deferred data={"relations." + attribute}>` per relation field, below the
    record, with a skeleton fallback.

- [ ] **Step 1: Write failing tests.**
  - Given `relations.cars` from the example, the card shows the heading `Cars`, two rows, and a link
    `Create car` to `create_href`. With `create_href: null`, there is no create link.
  - Searching `FLT-0002` and pressing Enter calls `router.reload` with `only: ['relations.cars']` and `data:
    { cars_search: 'FLT-0002', cars_page: 1 }`. Next page calls it with `cars_page: 2`.
  - Before the deferred prop arrives, the skeleton (`role="status"`, name `Loading cars`) is shown.
  - The existing `ResourceIndex` tests still pass unchanged.
- [ ] **Step 2: Run and confirm failure.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run and confirm success.** `npx vitest run`, `npm run build`, smoke, and a hand check of
  `/admin/resources/locations/1` on both ports: search, page, and create a car from the card. Expected: green,
  with the location locked on the form.
- [ ] **Step 5: Commit** the UI and dist: `git commit -m "feat(pulsar-ui): relation cards on the detail page"`.

### Task 11: Go MorphTo and MorphMany, and the read-only Unavailabilities resource

**Files:**
- Modify: `pulsar-go/relations.go`, `pulsar-go/fields.go`, `pulsar-go/pages.go`
- Modify: the docs and skill
- Create: `pulsar-go-demo/admin/unavailabilities.go`, `pulsar-go-demo/policies/unavailability.go`
- Modify: `admin/cars.go`, `admin/drivers.go`, `bootstrap/app.go`
- Test: `pulsar-go/relations_test.go`, `pulsar-go-demo/tests/feature/panel_morph_test.go` (create)

**Interfaces:**
- Produces:
  - `func MorphTo(label, name string, types ...MorphTypeMapping) Field`, where `func MorphType(value, resourceKey
    string) MorphTypeMapping`. It reads `<name>_type` and `<name>_id` and is never shown on forms.
  - `func MorphMany(label, attribute, resourceKey, name string) Field`. Its relation index adds `<name>_type =
    <this resource's morph value>`, taken from the target's MorphTo mapping. Its `create_href` is always `null`.
  - Boot errors:
    - `panel: morph type "car" on "unavailabilities" maps to unknown resource "carz"`
    - `panel: field "unavailabilities" on "cars" needs a MorphTo "unavailable" on "unavailabilities" that lists "cars"`
- Unavailabilities:
  - Title: `"{Reason} {starts_at as YYYY-MM-DD}"`, e.g. `Maintenance 2026-12-06`.
  - Fields: `MorphTo("Applies to", "unavailable", MorphType("car", "cars"), MorphType("driver", "drivers"))`,
    a reason Badge (`maintenance` and `cleaning` → `warning`, `vacation` → `info`, `sick` → `danger`,
    `other` → `neutral`), `DateTime` for Starts and Ends, and `Text` for Notes.
  - Policy: view_any and view follow the target's tenant rules. Create, update and delete are denied.

- [ ] **Step 1: Write failing tests.**
  - `relations_test.go`: the two boot errors.
  - `panel_morph_test.go`:
    - `TestUnavailabilityShowsWhatItAppliesTo`: unavailability 1's value is `{"type": "car", "id": 4, "title":
      <car 4's title>, "href": "/admin/resources/cars/4"}`.
    - `TestUnavailabilityOfADriver`: id 3 → `{"type": "driver", "id": 2, "title": "Priya Shah", ...}`.
    - `TestCarShowsItsUnavailabilities`: the partial reload of `relations.unavailabilities` on car 4 gives one
      row (id 1) and `create_href == null`.
    - `TestCoordinatorCannotSeeGlobexUnavailabilities`: driver 5 is at Globex, so unavailability 4 is a 404 for
      the Acme coordinator and is missing from their index.
    - `TestUnavailabilitiesAreReadOnly`: `/admin/resources/unavailabilities/new` is a 403, and PUT and DELETE on
      id 1 are 403s.
- [ ] **Step 2: Run and confirm failure.** Expected: FAIL.
- [ ] **Step 3: Implement.** Demo: Cars and Drivers each get
  `MorphMany("Unavailabilities", "unavailabilities", "unavailabilities", "unavailable")`. Unavailabilities is
  registered last. Then the docs and skill.
- [ ] **Step 4: Run and confirm success.** Both modules, vet, conformance, smoke. Expected: green.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-go): MorphTo and MorphMany, read-only Unavailabilities"`.

### Task 12: Rust MorphTo and MorphMany

**Files:**
- Modify: `pulsar-rust/src/relations.rs`, `field.rs`, `resource.rs`
- Modify: the docs and skill
- Create: `pulsar-rust-demo/src/admin/unavailabilities.rs`, `src/policies/unavailability.rs`
- Modify: the demo's `cars.rs`, `drivers.rs`, `mod.rs`, `app.rs`
- Test: `pulsar-rust-demo/tests/panel_morph.rs` (create)

**Interfaces:**
- Produces:
  - `Field::morph_to(label, type_column, id_column)`, plus `.type_of::<R: Resource<User = U>>(value: &'static
    str)`. The stored value comes from the model's `MorphType<_>` via its morph map, giving `"car"` and
    `"driver"`.
  - `Field::morph_many::<R: Resource<User = U>>(label, name: &'static str)`.
- The `PanelServiceProvider` boot errors match Task 11's wording.

- [ ] **Step 1: Write failing tests.** `panel_morph.rs` mirrors Task 11's demo tests, with the same values.
- [ ] **Step 2: Run and confirm failure.** Expected: FAIL.
- [ ] **Step 3: Implement**, then the demo changes, docs and skill.
- [ ] **Step 4: Run and confirm success.** Both crates, clippy, fmt, conformance, smoke. Expected: green.
- [ ] **Step 5: Commit.** `git commit -m "feat(pulsar-rust): MorphTo and MorphMany, read-only Unavailabilities"`.

### Task 13: UI MorphTo, plus MorphMany cards

**Files:**
- Create: `pulsar-ui/src/fields/MorphToField.tsx`, `MorphToField.test.tsx`
- Modify: `pulsar-ui/src/fields/index.ts`, `pulsar-ui/src/pages/Panel/ResourceDetail.tsx`

**Interfaces:**
- Consumes: `MorphValue`, the descriptor's `types`, and `RelationCard` from Task 10.
- Produces: `fields.morph_to` `{ Index, Detail }`. `morph_many` fields render through `RelationCard`.

- [ ] **Step 1: Write failing tests.**
  - `{type: "driver", id: 2, title: "Priya Shah", href: "/admin/resources/drivers/2"}` renders `Driver: ` plus a
    link `Priya Shah`; the type label comes from `types`.
  - An out-of-scope value renders `Driver #2` with no link.
  - A detail page with a `morph_many` field renders its card with no create link.
- [ ] **Step 2: Run and confirm failure.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run and confirm success.** `npx vitest run`, `npm run build`, smoke, and a hand check of car 4 and
  `/admin/resources/unavailabilities` on both ports. Expected: green.
- [ ] **Step 5: Commit** the UI and dist: `git commit -m "feat(pulsar-ui): MorphTo field and MorphMany cards"`.

### Task 14: Conformance for relations, and closing checks

**Files:**
- Modify: `conformance/scenarios.json`, `conformance/run.mjs`, `conformance/README.md`
- Modify: the scenario runners in `pulsar-go-demo/tests/feature/conformance_test.go` and
  `pulsar-rust-demo/tests/conformance.rs`
- Modify: the reinstalled skills under `pulsar-{go,rust}-demo/.agents/skills/building-pulsar-panels/`

**Interfaces:**
- Produces: an optional scenario field `"partial": ["relations.cars"]`. Both runners send `X-Inertia-Partial-Data`
  (comma-joined) and `X-Inertia-Partial-Component` from it.

- [ ] **Step 1: Write the scenarios, which fail at first:**
  - `location-detail` (schema `resource-detail`)
  - `location-detail-cars` (partial `relations.cars`)
  - `location-detail-cars-page-2` (adds `?cars_page=2`; schema-only, since the seed has no page 2: assert `rows`
    is empty and `page` is 2)
  - `car-index-belongs-to-badge-color` (schema `resource-index`)
  - `driver-detail-decimal`
  - `unavailability-index-morph-to`
  - `car-detail-unavailabilities` (partial `relations.unavailabilities` on car 4)
  - `car-create-from-location` (`/admin/resources/cars/new?via=locations&via_id=1`, schema `resource-form`)

  All are `as: "admin@fleet.test"`, in both languages.
- [ ] **Step 2: Run and confirm failure.** `node conformance/run.mjs`. Expected: FAIL (no partial support yet).
- [ ] **Step 3: Implement partial support in both runners.** Then run `go run . panel:skills` and `cargo run --
  panel:skills` in the demos, so the reinstalled skills carry the new field lists.
- [ ] **Step 4: Run every suite.**
  - `cd pulsar-ui && npx vitest run && npx tsc --noEmit`
  - `cd pulsar-go && go test ./... -count=1 && go vet ./...`
  - `cd pulsar-go-demo && go test ./... -count=1`
  - `cd pulsar-rust && cargo test && cargo clippy --all-targets`
  - `cd pulsar-rust-demo && cargo test && cargo clippy --all-targets`
  - `node conformance/run.mjs`
  - `node scripts/smoke.mjs`

  Expected: all green, with Go and Rust captures equal for every new scenario.
- [ ] **Step 5: Commit.** `git commit -m "test(conformance): relations, morphs and the new fields compared in both languages"`.
