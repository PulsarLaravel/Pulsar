# Getting Around Related Records Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Resource pages show a breadcrumb trail built from parent links. Relation cards collapse and group into
tabs, loading only when opened. A relation card can create a record in a pop-up. The fleet demo gains its missing
cards.

**Architecture:**
- Each core:
  - learns a `parent` flag on BelongsTo and `collapsed` / `tab` on relation-card fields;
  - checks them at boot;
  - adds a `breadcrumbs` prop to the four resource pages;
  - sends collapsed and hidden-tab relations as Inertia optional props instead of deferred;
  - lets store redirect to a panel-internal `return` path.
- The UI:
  - renders breadcrumbs in the layout's existing nav;
  - wraps relation cards in collapsible and tabbed shells that partial-reload on open;
  - opens the create form in a dialog fed by an Inertia JSON `GET`.

**Tech Stack:**
- Go: `go.laravel.com` v0.2.0 (`inertia.Defer`, `inertia.Optional`).
- Rust: laravel-rust 0.2.0 (`inertia::defer`, `inertia::optional`).
- UI: React with `@inertiajs/react` 3.11.

**Spec:** `docs/superpowers/specs/2026-12-06-plan-13-relation-navigation-design.md`

## Global Constraints

**Payloads**
- Go and Rust payloads are identical, including `deferredProps`, `liveProps` and which props are omitted as optional.
- `breadcrumbs` is `[{ "label": string, "href": string | null }]`.
  - It is required on ResourceIndex, Lens, ResourceDetail and ResourceForm.
  - The last item has `href: null`.

**Breadcrumbs**
- The walk goes up at most 5 ancestors.
- It stops at the first ancestor that is null, missing, out of scope or fails View.
- Create labels read `New <singular label, lower-cased>`, as in `New vehicle`. Edit reads `Edit`.

**Relation descriptors**
- They gain `collapsed: boolean` and `tab: string | null`.

**Local storage keys**
- `pulsar:relations:<resource key>:<attribute or tab name>` holds `"open"` or `"closed"`.
- `pulsar:tabs:<resource key>:<tab name>` holds the active tab's attribute.

**`return`**
- Accepted only when it starts with `<panel path>/` and contains no `//` and no `:`. Otherwise it's ignored.

**Code style**
- no comments;
- no single-letter names, except Go's `t` and `fake`;
- guard clauses;
- ternaries split across lines;
- `cargo fmt`, never Prettier `--write`;
- commit to main with the `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` footer.

**Building and seeding**
- Build and test Rust through `pulsar-rust-demo`.
- Never `migrate:fresh` a dev database.
- Prefix node commands with `export DYLD_LIBRARY_PATH=/opt/homebrew/Cellar/simdjson/5.3.0/lib`.

## Review Focus

- **A user who can view a reservation but not the vehicle's company:** the trail ends at the location, and the company
  title appears nowhere in the payload. Tested in Tasks 2 and 3.
- **`return=//evil.test`, `return=https://evil.test`, or `return=/elsewhere`:** each redirects to the new record, as
  today. Tested in Tasks 2 and 3.
- **A live broadcast while a tab is hidden:** the hidden tab's relation is not fetched. Tested in Task 5, through the
  live transport filter.
- **Opening a collapsed card twice, quickly:** at most one partial reload is in flight. Tested in Task 5.
- **A validation error in the pop-up:** the dialog stays open, shows the error, and the parent page keeps its state.
  Tested in Task 5.

---

### Task 1: Contract

**Files:**
- Modify: `docs/protocol/field.schema.json` (relation descriptor kinds `has_many`, `morph_many`, `activity`)
- Modify: `docs/protocol/resource-index.schema.json`
- Modify: `docs/protocol/lens.schema.json`
- Modify: `docs/protocol/resource-detail.schema.json`
- Modify: `docs/protocol/resource-form.schema.json`
- Modify: `docs/protocol/examples/*.json` and the variants
- Regenerate: `pulsar-ui/src/protocol.ts`
- Test: `pulsar-ui/src/protocol.test.ts` (the examples validate)

**Interfaces:**
- Produces:
  - `$defs/breadcrumbs`, as `Breadcrumb { label: string; href: string | null }`, required on the four page schemas;
  - `collapsed: boolean` and `tab: string | null` (both required) on relation-card descriptors.

- [ ] Add the definitions. Run `npm test -- protocol` in `pulsar-ui`. Expected: FAIL, because the examples lack
  `breadcrumbs`.
- [ ] Update the examples:
  - detail and form examples get a realistic trail;
  - relation descriptors get `"collapsed": false, "tab": null`.

  Regenerate `protocol.ts` the way Plan 12 did. Run the tests. Expected: PASS.
- [ ] Commit `feat(protocol): breadcrumbs and collapsible, tabbed relation descriptors`.

### Task 2: Go core

**Files:**
- Modify: `pulsar-go/fields.go` (`Parent`, `Collapsed`, `Tab` and their descriptor output)
- Modify: `pulsar-go/relations.go` (deferred or optional per relation)
- Create: `pulsar-go/breadcrumbs.go`
- Modify: `pulsar-go/pages.go` (the `breadcrumbs` prop on index, lens, detail, edit and create; `return` on store)
- Modify: the boot checks (wherever HasMany is checked today)
- Modify: `pulsar-go/docs/resources.md` (a "Breadcrumbs" section and a "Collapsing and tabs" section)
- Test: `pulsar-go-demo/tests/feature/panel_breadcrumbs_test.go`
- Test: `pulsar-go-demo/tests/feature/panel_relation_cards_test.go`
- Test: `pulsar-go/relations_test.go` (boot errors)

**Interfaces:**
- Produces:
  - `func (f Field) Parent() Field`, valid on BelongsTo only (it panics on another kind, like other misuse);
  - `func (f Field) Collapsed() Field`;
  - `func (f Field) Tab(name string) Field`;
  - unexported `(p *Panel) breadcrumbs(ctx, definition, record) ([]map[string]any, error)`.

- [ ] **Write the failing breadcrumb tests**, using the demo after Task 6's demo declarations. Add those declarations in
  this task's test setup through `bootstrap.Packages(change...)`, so the task stands alone.
  - `TestVehicleDetailBreadcrumbs`: trail `[{Companies,/admin/resources/companies},{Acme…,/admin/resources/companies/1},
    {<location 1 name>,/admin/resources/locations/1},{<vehicle 1 title>,null}]`.
  - `TestEditBreadcrumbsEndWithEdit`.
  - `TestCreateViaBreadcrumbs`: for `/admin/resources/vehicles/new?via=locations&via_id=1`, the location trail is all
    linked, then `{New vehicle,null}`.
  - `TestIndexAndLensBreadcrumbs`.
  - `TestTrailStopsAtHiddenAncestor`: the test creates role `vehicle-viewer` with `view reservations`, `view vehicles`
    and `view locations`, and assigns it to a new Acme user. On a reservation's detail page the first item is
    `{Locations,/admin/resources/locations}`, and the body doesn't contain the company's name.
  - `TestTrailStopsAtNullParent`: `admin@fleet.test` with a null company reads `[{Users,…},{Ada Admin,null}]`.

  Run them. Expected: FAIL.
- [ ] **Implement `Parent()`, the walk and the prop.**
  - Each ancestor loads through its resource's scoped query plus View policy.
  - The first item's href is null when the admin fails that resource's ViewAny.
  - Run the tests. Expected: PASS.
- [ ] **Boot checks.** Write `TestBootRejectsTwoParents` and `TestBootRejectsParentLoop`, each expecting a boot error
  naming the resource. Implement them. Expected: PASS.
- [ ] **Relation cards.** Write the tests:
  - `TestCollapsedRelationIsOptional`: `relations.activity` is absent from props and from `deferredProps` on a vehicle
    page, and a partial reload with `only=relations.activity` returns it.
  - `TestTabGroupDefersOnlyFirstTab`: `relations.reservations` is deferred, `relations.unavailabilities` is optional.
  - `TestRelationDescriptorsCarryCollapsedAndTab`.
  - `TestCollapsedTabGroupIsAllOptional`: when the first tab member is `Collapsed()`, every member of the group is
    optional and none is deferred.
  - `TestOptionalRelationsStayLive`: with Reverb, `liveProps` still lists `relations.unavailabilities`.

  Implement with `inertia.Optional` in place of `inertia.Defer`. Expected: PASS.
- [ ] **`return` on store.** Write the tests:
  - `TestStoreRedirectsToReturn`: `return=/admin/resources/locations/1` redirects there and flashes `Created.`.
  - `TestStoreIgnoresForeignReturn`: the table `//evil.test`, `https://evil.test`, `/elsewhere`, `/admin//x` each
    redirect to the new record.
  - `TestStoreValidationFailureGoesBack`: the referer is the parent page, and so is the redirect.

  Implement. Expected: PASS.
- [ ] Run `go vet ./... && go test ./...` in `pulsar-go` and `pulsar-go-demo`. Expected: PASS. Update the docs.
- [ ] Commit `feat(pulsar-go): breadcrumbs from parent links, collapsible and tabbed relations, return after create`.

### Task 3: Rust core

**Files:**
- Modify: `pulsar-rust/src/field.rs` (`parent()`, `collapsed()`, `tab(&'static str)`)
- Modify: `pulsar-rust/src/relations.rs`
- Create: `pulsar-rust/src/breadcrumbs.rs`
- Modify: `pulsar-rust/src/pages.rs` and the boot checks in `resource.rs` / `lib.rs`
- Modify: `pulsar-rust/docs/resources.md`
- Test: `pulsar-rust-demo/tests/panel_breadcrumbs.rs`
- Test: `pulsar-rust-demo/tests/panel_relation_cards.rs`

**Interfaces:**
- Consumes: Task 1's schema and Task 2's payloads, which must match byte for byte.
- Produces:
  - `Field::parent(self) -> Self`, BelongsTo only (it panics otherwise, like `required` misuse);
  - `Field::collapsed(self) -> Self`;
  - `Field::tab(self, name: &'static str) -> Self`.

- [ ] Port Task 2's tests with the same names in snake_case and the same assertions. Run
  `cargo test -q --test panel_breadcrumbs --test panel_relation_cards`. Expected: FAIL.
- [ ] Implement until they pass. Use `inertia::optional` for collapsed and non-first tabs, and add the boot checks.
- [ ] Run `cargo fmt && cargo clippy -q --all-targets && cargo test -q` in `pulsar-rust-demo`. Expected: PASS.
- [ ] Commit `feat(pulsar-rust): breadcrumbs from parent links, collapsible and tabbed relations, return after create`.

### Task 4: Conformance

**Files:**
- Modify: `conformance/scenarios.json`
- Modify: the Go and Rust conformance harnesses, if a scenario key is new

**Interfaces:**
- Consumes: Tasks 2 and 3.

- [ ] Add these scenarios (all `as: admin@fleet.test`, both languages):

  | Scenario | Request |
  | --- | --- |
  | `vehicle-detail-trail` | `/admin/resources/vehicles/1` |
  | `location-edit-trail` | `/admin/resources/locations/1/edit` |
  | `vehicle-create-via-location` | `/admin/resources/vehicles/new?via=locations&via_id=1` |
  | `user-detail-null-parent` | the detail page of `admin@fleet.test` |
  | `vehicle-tab-unavailabilities` | partial `relations.unavailabilities` |
  | `vehicle-collapsed-activity` | partial `relations.activity` |
  | `store-with-return` | POST a location with `return=/admin/resources/companies/1` |
  | `store-with-foreign-return` | the same POST with `return=//evil.test` |

  Run `npm run -s run` then `npx vitest run` in `conformance`. Expected: all pass, identical captures.
- [ ] Commit `test(conformance): breadcrumbs, optional relations and return after create`.

### Task 5: UI

**Files:**
- Create: `pulsar-ui/src/components/Breadcrumbs.tsx`
- Modify: `pulsar-ui/src/layouts/PanelLayout.tsx` (a `breadcrumbs` prop)
- Modify: `pulsar-ui/src/pages/Panel/{ResourceIndex,Lens,ResourceDetail,ResourceForm}.tsx` (pass `breadcrumbs`)
- Create: `pulsar-ui/src/components/RelationShell.tsx` (the collapsible card frame with load-on-open)
- Create: `pulsar-ui/src/components/RelationTabs.tsx`
- Modify: `pulsar-ui/src/components/RelationCard.tsx` (the header chevron; create opens the dialog)
- Create: `pulsar-ui/src/components/CreateDialog.tsx`
- Modify: `pulsar-ui/src/pages/Panel/ResourceForm.tsx` (extract `ResourceFormBody` for page and dialog to share)
- Modify: `pulsar-ui/src/live.ts` (reload only loaded props)
- Tests:
  - `Breadcrumbs.test.tsx`;
  - `RelationShell.test.tsx`;
  - `RelationTabs.test.tsx`;
  - `CreateDialog.test.tsx`;
  - `live.test.ts`;
  - `ResourceDetail.test.tsx`.

**Interfaces:**
- Consumes: Task 1's `Breadcrumb` and the relation descriptor fields.
- Produces: `ResourceFormBody({ fields, values, action, errors, onSuccess? })`, which the page and the dialog share.

- [ ] Write the failing tests:
  - **Breadcrumbs:**
    - linked items render as links;
    - the last item has `aria-current="page"`;
    - without the prop, the layout shows the title as today.
  - **Collapse:**
    - collapsing writes `"closed"` under the storage key;
    - opening a card whose data is absent calls `router.reload({ only: ['relations.activity'] })` once, even after two
      quick clicks;
    - a stored `"open"` on mount triggers the load.
  - **Tabs:**
    - clicking a tab with no data reloads only that relation;
    - the active tab is stored;
    - a stored tab is restored and loaded.
  - **Dialog:**
    - clicking "Create vehicle" fetches `create_href` with `X-Inertia: true` and the current version, then renders the
      fields with the parent locked;
    - submitting posts with `return` set to the current page path;
    - an `errors` response keeps the dialog open and shows the message;
    - a success closes it;
    - a cmd-click doesn't open the dialog.
  - **Live:** the transport's reload `only` list excludes keys missing from `page.props`.

  Run `npm test`. Expected: FAIL.
- [ ] Implement to pass. Follow the Laravel Cloud look, using the existing `ui/` primitives:
  - the dialog from `ui/dialog`;
  - a chevron from lucide;
  - tabs as plain buttons with `role="tab"`.
- [ ] Run `npm test && npm run types:check && npm run build` in `pulsar-ui`, then copy the build into both cores' `dist`
  the way Plan 12 did. Expected: PASS.
- [ ] Commit `feat(pulsar-ui): breadcrumbs, collapsible and tabbed relation cards, create in a dialog`.

### Task 6: Demos

**Files:**
- Modify (Go): `pulsar-go-demo/admin/{vehicles,drivers,companies,locations,reservations,users}.go`
- Modify (Rust): the matching `pulsar-rust-demo/src/admin/*.rs`
- Modify: tests whose expectations move because vehicle, driver and company pages gain cards, such as the vehicle
  detail's deferred props and has-many tests
- Modify: `.agents` skill copies and `SKILL.md` index rows, if `resources.md` gained sections

**Interfaces:**
- Consumes: Tasks 2, 3 and 5.

- [ ] Declare in both languages:
  - **Vehicles:** `HasMany("Reservations", "reservations", "reservations", "vehicle_id").Tab("Bookings")`, the
    unavailabilities MorphMany `.Tab("Bookings")`, and `activity.Field().Collapsed()`.
  - **Drivers:** `HasMany("Reservations", …, "driver_id")`.
  - **Companies:** `HasMany("Users", "users", "users", "company_id").Collapsed()`.
  - **Parents:**

    | Resource | Field |
    | --- | --- |
    | Location | `company_id` |
    | Vehicle | `location_id` |
    | Driver | `location_id` |
    | Reservation | `vehicle_id` |
    | User | `company_id` |

  Remove Task 2's and Task 3's test-setup copies of these declarations.
- [ ] Run the full suites (`go test ./...`, `cargo test -q`) and conformance. Fix expectations that moved only because
  of the new cards, and note each one in the ledger. Expected: all pass, conformance identical.
- [ ] Commit `feat(demos): parents, reservation and user cards, bookings tab`.
