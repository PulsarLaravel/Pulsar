# Plan 4d: Metrics and Dashboards

Part of plan 4 (4a relationships, 4b filters and lenses, 4c actions, **4d metrics and dashboards**).

## Intent

Admins land on numbers that matter instead of a blank page: how many cars are out today, how bookings trend, how the
fleet splits by status, how busy each location is. The packages are the product. The demo's "Fleet overview"
dashboard replaces today's placeholder.

## Decided by the user (2026-12-04)

- **Placement (A):** metrics live on dashboards only. A panel can have several dashboards. Resource pages are
  unchanged; resource-page metrics may come later and reuse the same metric definitions.
- **Ranges:** trend and value metrics that declare ranges get a range picker (such as 7 / 30 / 90 days).
- "Dive in": the remaining calls below are mine.

## Approaches considered

- **A. Dashboards only.** Chosen.
- B. Dashboards and resource pages, as in Nova. A second place in the contract, and a ruling on whether cards follow
  the list's filters. Deferred.

## Goals

- Four metric kinds, the same shape in Go and Rust: **value**, **trend**, **partition**, **progress**.
- Every metric belongs to a resource. Its query starts from that resource's `Scope`, and it's shown only to users
  the resource's `ViewAny` allows. A hidden metric is left out, not an error.
- Several dashboards per panel. `{p}` shows the first; `{p}/dashboards/{key}` shows any.
- Go and Rust payloads identical, checked by conformance.

## Non-goals

- Metrics on resource index or detail pages.
- Caching, polling or live refresh.
- Time zones other than UTC for day boundaries.
- Sum, average or decimal values. Value metrics are whole numbers.
- A chart library. Charts are small SVG and plain markup.

## Anti-goals

- A metric that counts another tenant's records. Every metric query starts from the scoped query.
- A dashboard that errors because one resource is denied to the user. Its metrics are simply absent.

## Design (my calls)

### Metric kinds

- **Value:** a whole number from an app function, given the scoped query and a period. With ranges, the panel also
  computes the previous period of the same length, and the card shows the change. Without ranges the period is today.
- **Trend:** the panel counts records per UTC day on a timestamp or date column, over the last N days (today
  included), zeros included. Ranges are required.
- **Partition:** the panel counts records per option of a `Select` or `Badge` field on the resource, one count query
  per option, in option order. Options with no records are left out.
- **Progress:** an app function returns bars `{label, value, target}`, given the scoped query.

### Periods and ranges

- A range is a number of days. The current period runs from UTC midnight N−1 days ago to UTC midnight tomorrow. The
  previous period is the N days before it.
- The query param `range_<metric key>=<days>` picks a range. A value that isn't one of the metric's ranges is
  ignored, and the first range applies.
- Range labels: `Today` for 1, otherwise `Last {n} days`.

### Declaring (Go)

```go
panel.Options.Dashboards = []panel.Dashboard{{
    Key: "fleet", Label: "Fleet overview",
    Metrics: []panel.Metric{
        panel.ValueMetric("cars-out", "Cars out today", admin.Reservations, carsOut),
        panel.ValueMetric("completed", "Completed reservations", admin.Reservations, completed).Ranges(7, 30),
        panel.TrendMetric("reservations-per-day", "Reservations per day", admin.Reservations, "starts_at").Ranges(7, 14, 30),
        panel.PartitionMetric("cars-by-status", "Cars by status", admin.Cars, "status"),
        panel.ProgressMetric("utilization", "Utilization per location", admin.Cars, utilization),
    },
}}
```

- Value: `func(ctx, as *U, query *model.Builder[M], period panel.Period) (int64, error)`; `Period{Start, End time.Time}`.
- Progress: `func(ctx, as *U, query *model.Builder[M]) ([]panel.Bar, error)`; `Bar{Label string; Value, Target int64}`.

### Declaring (Rust)

`PanelServiceProvider::dashboard(Dashboard::new(key, label).metric(...))`, with `Metric::value::<R>(key, label, f)`
(`.ranges([7, 30])`), `Metric::trend::<R>(key, label, column).ranges([...])`, `Metric::partition::<R>(key, label,
"status")` and `Metric::progress::<R>(key, label, f)`. Value and progress functions are async and take the user,
the scoped query and (value) the `Period` by value.

### Boot errors

A bad dashboard or metric key, two dashboards or two metrics on one dashboard with one key, a trend without ranges,
a range that isn't between 1 and 365, a repeated range, a trend column that isn't a timestamp or date column, and a
partition attribute that isn't a `Select` or `Badge` field on the resource.

### Contract

`Panel/Dashboard` props add:

- `dashboard`: `{key, label}`, or `null` when the panel has no dashboards.
- `dashboards`: `[{key, label, href}]`.
- `metrics`: the visible metrics, in order. Each has `key`, `label` and `kind`, plus:
  - value: `value`, `previous` (`null` without ranges), `range` (`null` without ranges), `ranges`
  - trend: `points: [{date: "YYYY-MM-DD", value}]`, `total`, `range`, `ranges`
  - partition: `slices: [{value, label, count}]`
  - progress: `bars: [{label, value, target}]`
- `ranges` is `[{value, label}]`, and is `[]` for a value metric without ranges.

Routes: `GET {p}` (name `panel.home`) and `GET {p}/dashboards/{key}` (unknown → 404).

### UI

- Dashboard tabs when there's more than one dashboard.
- A grid of cards. Value cards show the number and, with ranges, the change against the previous period as a
  percentage (`—` when the previous value is 0). Trend cards draw an SVG line with the total. Partition cards draw
  labelled horizontal bars with counts. Progress cards draw a bar per row with `value / target`.
- A range `<select>` on cards that have ranges. Changing it reloads only `metrics`, keeping the other cards' params.
- With no visible metrics: "There is nothing here for you yet."

### Demo

"Fleet overview", in this order:
- **Cars out today** (value, Reservations): active reservations overlapping today.
- **Completed reservations** (value, Reservations, ranges 7 and 30): completed reservations ending in the period.
- **Reservations per day** (trend on `starts_at`, ranges 7, 14 and 30).
- **Cars by status** and **Cars by fuel type** (partitions on Cars).
- **Utilization per location** (progress, Cars): per location in scope, cars with an active reservation now against
  all cars there, in location-name order.

## Left to the builder

Card layout, the SVG drawing, and how the range picker reloads (an Inertia partial reload of `metrics` is expected).
