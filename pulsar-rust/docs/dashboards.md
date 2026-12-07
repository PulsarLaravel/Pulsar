# Dashboards and metrics

A dashboard is a page of metrics. The panel's home page shows the first dashboard, and every dashboard has its own
page at `/admin/dashboards/{key}`. Each metric counts records of one resource: it starts from that resource's
`scope`, so a tenant only ever sees its own numbers, and it's left out for users the resource's `view_any` denies.

```rust
use panel::{Bar, Dashboard, Metric, Period};

pub fn fleet() -> Dashboard<User> {
    Dashboard::new("fleet", "Fleet overview")
        .icon("layout-dashboard") // optional, shown in the sidebar's Dashboards section
        .metric(Metric::value::<ReservationsResource, _, _>("cars-out", "Cars out today", cars_out))
        .metric(Metric::value::<ReservationsResource, _, _>("completed", "Completed reservations", completed).ranges([7, 30]))
        .metric(
            Metric::trend::<ReservationsResource, _>("reservations-per-day", "Reservations per day", Reservation::starts_at)
                .ranges([7, 14, 30]),
        )
        .metric(Metric::partition::<CarsResource>("cars-by-status", "Cars by status", "status"))
        .metric(Metric::progress::<CarsResource, _, _>("utilization", "Utilization per location", utilization))
}
```

Register it with `PanelServiceProvider::dashboard(fleet())`.

Every metric card can be collapsed from its title, and the browser remembers it for each dashboard. A collapsed card
still counts its metric when the page loads.

## Value

A single whole number from your async function, which receives the signed-in user, the scoped query and a
`Period`:

```rust
async fn completed(_user: User, query: Builder<Reservation>, period: Period) -> laravel::Result<u64> {
    query
        .filter(Reservation::status.eq("completed"))
        .filter(Reservation::ends_at.ge(period.start))
        .filter(Reservation::ends_at.lt(period.end))
        .count()
        .await
}
```

- `period.start` is inclusive and `period.end` exclusive, both UTC midnights.
- With `.ranges([7, 30])` the card gets a range picker. The period is the last N days, today included, and the
  panel calls your function a second time for the N days before, so the card can show the change.
- Without ranges the period is today and there's no comparison.

## Trend

The panel counts records per UTC day on a `Timestamp` or `Date` column (optional ones too), over the chosen range,
and draws a line. Ranges are required.

## Partition

The panel counts records for each option of a `select` or `badge` field on the resource, one count query per
option, and leaves out options with no records.

## Progress

Bars of `value` out of `target` from your async function, which receives the signed-in user and the scoped query,
and returns `Vec<Bar>` (`Bar::new(label, value, target)`).

## Ranges

- A range is a number of days between 1 and 365. The first one is the default.
- The page reads the choice from `?range_<metric key>=<days>`. Any other value falls back to the first range.

## Boot errors

A bad dashboard or metric key, two dashboards or two metrics on one dashboard with one key, a trend without ranges,
a range outside 1–365 or listed twice, and a partition attribute that isn't a `select` or `badge` field all stop the
app at boot. `Dashboard::validate` returns the same message, for tests. An unknown dashboard is a 404.
