# Plan 4b: Filters and Lenses Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.
> Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Field filters, custom filters and lenses in both packages, the UI and the contract.

**Architecture:**
- Filters and lenses narrow the resource's scoped query: scope, then lens, then filters, then search, then order and
  page.
- Filter state lives in flat query params (`filter_<key>`, `filter_<key>_from`, `filter_<key>_to`).
- The index payload reports applied filter values and lists lenses.
- Lenses get their own route and the `Panel/Lens` page.

**Tech Stack:** Laravel Go v0.2.0, Laravel Rust 0.2.0, React and Inertia v3, JSON Schema and ajv, and conformance
captures.

**Spec:** `docs/superpowers/specs/2026-12-04-plan-4b-filters-lenses-design.md`

## Global Constraints

- Work on `main` (solo project).
- Name the product only in docs. Code uses the neutral `panel`.
- Code has no comments.
- No single-letter names, except Go's `t` and `fake`.
- Use guard clauses, and split ternaries across lines.
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Filter and lens queries always start from the resource `Scope`.
- Invalid filter input is ignored. It never causes a 500.
- Go and Rust payloads must be identical, and conformance compares them.

## Review Focus

1. **Crafted filter values**, such as another company's location id, `filter_status=bogus`, `filter_x_from=12/01`
   or an unknown `filter_nope`. Expected: ignored, `value: null`, unfiltered rows, never a 500. Tested in Tasks 2
   and 3.
2. **A lens or filter that would widen the scope.** Expected: a coordinator's lens results stay inside their
   company. Tested in Tasks 5 and 6.
3. **Pagination links drop filters.** Expected: page links keep the `filter_*` params. Tested in Task 4.
4. **A DateTime date range's `to` day.** Expected: `to=2026-12-06` includes rows timestamped during Dec 6. Tested
   in Tasks 2 and 3.
5. **An unknown lens key.** Expected: 404. Tested in Tasks 5 and 6.

---

### Task 1: Contract

**Files:** `docs/protocol/resource-index.schema.json`, new `docs/protocol/lens.schema.json`, `shared` if needed,
the examples (Index gains `filters` and `lenses`, new `Panel-Lens.json`), the README,
`pulsar-ui/scripts/protocol-types.mjs`, `pulsar-ui/src/protocol.ts` (regenerated), `pulsar-ui/src/protocol.test.ts`,
and both backends' minimal `filters: []` and `lenses: []` on the index payload, so live captures stay valid.

**Produces:**
- The `filter` def `{key, label, kind: select|boolean|date_range, options?, value}` and the `lensLink` def
  `{key, label, href}`.
- `ResourceIndexProps.filters` and `lenses` (required).
- `LensProps` = index payload plus `lens: {key, label}`.

- [ ] Write the failing protocol tests:
  - The index example validates.
  - An index without `filters` is rejected.
  - A filter of kind `select` with no options is rejected.
  - A date-range value `{from, to}` is accepted.
  - The lens example validates.
- [ ] Implement the schemas, examples and generated types. Go and Rust emit `"filters": []` and `"lenses": []`.
- [ ] Run the UI tests, tsc, both backends' tests and conformance. Expected: green.
- [ ] Commit: `feat(contract): filters and lenses in the index payload, and the lens page`.

### Task 2: Go filters

**Files:**
- `pulsar-go/filters.go` (new), `fields.go`, `pages.go`, `registry.go`, `resource.go`
- the docs and skill
- the demo's `admin/cars.go` and `admin/drivers.go`
- tests: `pulsar-go/filters_test.go`, `pulsar-go-demo/tests/feature/panel_filters_test.go`

**Produces:**
- `Field.Filterable()`.
- `type Filter[M, U any]`, built by:
  - `SelectFilter[M, U](key, label string, options func(ctx) ([]Option, error), apply func(ctx, *U,
    *model.Builder[M], string) (*model.Builder[M], error))`
  - `BooleanFilter[M, U](key, label, apply func(ctx, *U, *model.Builder[M]) (...))`
  - `DateRangeFilter[M, U](key, label, apply func(ctx, *U, *model.Builder[M], *date.Date from, *date.Date to)
    (...))`
- `Resource.Filters []Filter[M, U]`.
- `index(ctx, search, page, filters url.Values)`.
- Boot errors:
  - `panel: field "make" on "cars" can't be filtered`
  - `panel: two filters on "cars" use the key "status"`

- [ ] Write the failing tests:
  - Package:
    - Filterable on a Text field fails boot.
    - Duplicate keys fail boot.
    - Date-range parsing accepts `2026-12-01` and rejects `12/01/2026`.
  - Demo:
    - `TestIndexListsFilters`: Cars filters are, in order, `status`, `location_id`, `fuel_type` and `available`.
      They have the right kinds, status options come from the badge map, location options are the coordinator's
      three Acme garages, and every value is null.
    - `TestFilterByStatus`: `filter_status=maintenance` gives only cars with that status and `value == "maintenance"`.
    - `TestFilterByLocationOutsideScopeIsIgnored`: a coordinator with `filter_location_id=4` gets all Acme cars and
      `value == null`.
    - `TestBogusFilterValuesAreIgnored`: `filter_status=bogus`, `filter_available_from=12/01`, `filter_nope=1` all
      give 200 and unfiltered rows.
    - `TestAvailableBetweenExcludesBusyCars`: car 4, with unavailability Dec 6–9, is excluded by `from=2026-12-07`
      and `to=2026-12-08`, and is present for `from=2026-12-10`.
    - `TestDateTimeRangeIncludesWholeToDay`: an Unavailabilities `starts_at` filter (filterable in the demo)
      `to=2026-12-06` includes unavailability 1, which starts at Dec 6 00:00.
    - `TestDriversUnavailableThisWeek`: create an unavailability for driver 1 starting tomorrow. The filter lists
      driver 1 and not driver 3.
    - `TestFiltersCombineWithSearch`: `filter_status=available&search=Mercedes` gives only available Mercedes cars.
- [ ] Implement. The demo order is fields then custom filters, as listed. Unavailabilities' `Starts` field becomes
  filterable.
- [ ] Update the docs and skill. Run both modules, vet, conformance and smoke. Expected: green.
- [ ] Commit: `feat(pulsar-go): field and custom filters on the index`.

### Task 3: Rust filters

- Mirrors Task 2:
  - `Field::filterable()`
  - `Filter::select(key, label, options_fn, apply_fn)`, `Filter::boolean(key, label, apply_fn)` and
    `Filter::date_range(key, label, apply_fn)`
  - `fn filters() -> Vec<Filter<Self::Model, Self::User>>` defaulting to empty
- Same boot errors and the same demo tests in `pulsar-rust-demo/tests/panel_filters.rs`.
- Conformance must be identical.
- Commit: `feat(pulsar-rust): field and custom filters on the index`.

### Task 4: UI filter bar

**Files:** new `pulsar-ui/src/components/FilterBar.tsx` and its test, `ResourceIndex.tsx` and
`ResourceIndex.test.tsx`.

**Produces:** `FilterBar({ filters, onChange(params: Record<string, string>) })` and `filterParams(filters)`.

- [ ] Write the failing tests:
  - Choosing "Maintenance" visits `/admin/resources/cars?filter_status=maintenance` with no page param.
  - Checking a boolean filter adds `filter_<key>=1`.
  - Setting a date `from` adds `filter_<key>_from`.
  - "Clear filters" appears only when a value is set, and visits without any `filter_*`.
  - The page links keep the active `filter_*` and search params.
- [ ] Implement, build and run smoke.
- [ ] Commit the UI and dist: `feat(pulsar-ui): filter bar on resource lists`.

### Task 5: Go lenses

**Produces:**
- `type Lens[M, U any] struct { Key, Label string; Query func(ctx, *U, *model.Builder[M]) (*model.Builder[M],
  error); Fields []Field }`.
- `Resource.Lenses`.
- The route `GET /resources/{key}/lenses/{lens}`.
- The index's `lenses` links.
- Boot errors:
  - an invalid lens key, with the same message format as resource keys
  - `panel: two lenses on "cars" use the key "x"`

- [ ] Write the failing tests:
  - `TestCarsHighMileageLens`: it lists cars with mileage of 20,000 or more, highest first, and its `fields` are the
    lens's six.
  - `TestDriversLicensesExpiringLens`: create a driver whose licence expires in 30 days. They're listed, and the
    seeded drivers whose expiry is years away are not.
  - `TestLensStaysInScope`: the coordinator's High mileage lens has no Globex cars.
  - `TestUnknownLensIsNotFound`
  - `TestLensAppliesFiltersAndSearch`
  - `TestIndexListsLenses`: Cars `lenses == [{key: "high-mileage", label: "High mileage", href:
    "/admin/resources/cars/lenses/high-mileage"}]`.
  - `TestLensMatchesSchema`
- [ ] Implement, then the docs and skill. Run both modules, vet, conformance and smoke.
- [ ] Commit: `feat(pulsar-go): lenses`.

### Task 6: Rust lenses

- Mirrors Task 5: `Lens::new(key, label, query_fn).fields(...)` and `fn lenses()`. The tests are in
  `pulsar-rust-demo/tests/panel_lenses.rs`.
- Commit: `feat(pulsar-rust): lenses`.

### Task 7: UI lens page

**Files:** new `pulsar-ui/src/pages/Panel/Lens.tsx` and its test, and `ResourceIndex.tsx`, which shows the lens links.

- [ ] Write the failing tests:
  - The lens page shows the heading `High mileage`, a back link `Cars`, the table and the filter bar.
  - The index shows the lens links.
  - The bundle test mounts `Panel/Lens` from the example.
- [ ] Implement, build and run smoke.
- [ ] Commit: `feat(pulsar-ui): lens page and lens links`.

### Task 8: Conformance and closing checks

- Add these scenarios:
  - `cars-filter-status`
  - `cars-filter-location-out-of-scope` (as the coordinator)
  - `cars-filter-available`
  - `cars-filter-bogus`
  - `drivers-index-filters`
  - `cars-lens-high-mileage`
  - `drivers-lens-licenses`
  - `cars-lens-unknown`
- Reinstall the skills in both demos.
- Run every suite, clippy, vet, fmt and smoke.
- Commit: `test(conformance): filters and lenses in both languages`.
