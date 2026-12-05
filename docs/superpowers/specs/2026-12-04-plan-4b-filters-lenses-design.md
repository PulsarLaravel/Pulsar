# Plan 4b: Filters and lenses

Part of plan 4 (4a relationships, **4b filters and lenses**, 4c actions, 4d metrics and dashboards). The user picked
approach C on 2026-12-04 and asked to dive in without further questions, so everything not marked as theirs is my
call.

## Intent

Admins narrow a list to what they need: cars that are out, drivers at one location, cars free next week. Lenses are
saved, named views of a resource with their own query, such as "Licenses expiring in 60 days". The packages are the
product. The demo only proves them.

## Goals

- **Field filters** (the user's choice C, part one). One call on a field makes it filterable, with no query code.
- **Custom filters** (choice C, part two). A filter with a label, a kind and an apply function, for anything a single
  column can't express.
- **Lenses.** A named query over a resource with its own URL, page, fields, search, paging and filters.
- Filter state lives in the URL, so a filtered list can be shared and survives a reload.
- Both languages produce identical payloads, which conformance checks.

## Non-goals

- Filters on relation cards. They keep search and paging only.
- Number-range filters, multi-select filters and saved per-user filter presets.
- Lens-specific actions and metrics, which come in 4c and 4d.
- A Reservations resource. The two lenses in the master spec that need it wait for 4c.

## Anti-goals

- A filter or lens that reaches outside the resource's `Scope`. The scope always runs first, and filters and lens
  queries can only narrow it.
- A crafted filter value causing a 500 or matching rows it shouldn't. Unknown filters and invalid values are
  ignored, and the payload reports what was actually applied.

## Approaches (user picked C)

- A. Filter objects with app query code only. Flexible, but every app writes code for "status is X".
- B. Field-derived filters only. No code, but can't express date windows or "unavailable this week".
- **C. Both.** Field filters for the common cases, custom filters for the rest. Chosen.

## Design (my calls)

### Field filters

`.Filterable()` (Go) and `.filterable()` (Rust) on these fields:

| Field | Filter kind | Options | Query |
| --- | --- | --- | --- |
| Select | `select` | the field's options | `column = value` |
| Badge | `select` | the `map` keys, labelled with the first letter capitalized | `column = value` |
| BelongsTo | `select` | the related resource's scoped options, as on forms | `column = id` |
| Date, DateTime | `date_range` | none | `column >= from` and/or `column <= to` (DateTime: `to` covers the whole day) |

Calling it on any other field is a boot error: `panel: field "make" on "cars" can't be filtered`.
The filter key is the attribute.

### Custom filters

Go: `Filters []panel.Filter[M, U]` on `Resource`, built with `panel.SelectFilter(key, label, options, apply)`,
`panel.BooleanFilter(key, label, apply)` and `panel.DateRangeFilter(key, label, apply)`. Rust:
`fn filters() -> Vec<Filter<Self::Model, Self::User>>` on `Resource`, defaulting to empty, with `Filter::select`,
`Filter::boolean` and `Filter::date_range`. `apply` receives the context or user, the scoped query and the parsed
value, and returns the narrowed query. A filter key that clashes with another filter is a boot error.

### URL

- Select: `filter_<key>=<value>`
- Boolean: `filter_<key>=1`
- Date range: `filter_<key>_from=YYYY-MM-DD` and/or `filter_<key>_to=YYYY-MM-DD`

Search, page and other filters keep their values when one changes; changing a filter resets to page 1.

### Validation

- A select value outside the filter's options (for BelongsTo, outside scope) is ignored.
- A boolean value other than `1` is ignored.
- A date that doesn't parse as `YYYY-MM-DD` is ignored.
- An unknown `filter_*` key is ignored.

The payload reports only the applied values, so the UI shows exactly what took effect.

### Contract

`resource-index` gains a required `filters` array:

```json
{ "key": "status", "label": "Status", "kind": "select",
  "options": [{ "value": "available", "label": "Available" }], "value": "out" }
```

`value` is `null` when the filter is inactive. A select value is a string or number, a boolean value is `true`, and
a date-range value is `{ "from": "2026-12-01" | null, "to": "2026-12-07" | null }`. `options` is only on `select`.

`resource-index` also gains a required `lenses: [{ key, label, href }]` array. The new `lens` page schema has the
index payload plus `lens: { key, label }`.

### Lenses

- Go: `Lenses []panel.Lens[M, U]` with `Key`, `Label`, `Query func(ctx, as *U, q *model.Builder[M])
  (*model.Builder[M], error)` and optional `Fields []Field`, which default to the resource's index fields.
- Rust: `fn lenses() -> Vec<Lens<Self::Model, Self::User>>`, with
  `Lens::new(key, label, query_fn).fields(vec![...])`.
- Route: `GET {panel}/resources/{key}/lenses/{lens}`, page component `Panel/Lens`. Unknown lens: 404. It needs
  `ViewAny` on the resource. Lens keys follow the resource-key rules, and a duplicate is a boot error.
- Query order: scope, then lens query, then filters, then search, then `id desc` unless the lens orders, then 25 per
  page.
- The index page lists the lenses as links. The lens page has a back link to the index.

### UI

- A filter bar above the index and lens tables:
  - a native select per select filter, with "Any" first
  - a checkbox per boolean filter
  - two date inputs per date range
  - "Clear filters" when any filter is active
- Changing a filter visits the same URL with updated params, preserving state and scroll.
- Lens links appear next to the search box. `Panel/Lens` reuses `ResourceTable`.

### Demo

- **Cars:**
  - Status, Fuel type and Location become filterable.
  - Custom date range "Available between": excludes cars with an unavailability or reservation overlapping the
    window.
  - Lens "High mileage": cars with mileage of 20,000 or more, highest first, showing Year, Make, Model, License
    plate, Location and Mileage.
- **Drivers:**
  - Status and Location become filterable.
  - Custom boolean "Unavailable this week": drivers with an unavailability overlapping the next 7 days from now.
  - Lens "Licenses expiring in 60 days": `license_expiry` between today and today plus 60 days, soonest first.

## Left to the builder

Exact component markup, the select labels for "Any" and "Clear", and test data that makes the time-relative demo
filters deterministic. Create rows relative to now rather than freezing the clock.
