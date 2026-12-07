# Dashboards and metrics

A dashboard is a page of metrics. The panel's home page shows the first dashboard, and every dashboard has its own
page at `/admin/dashboards/{key}`. Each metric counts records of one resource: it starts from that resource's
`Scope`, so a tenant only ever sees its own numbers, and it's left out for users the resource's `ViewAny` denies.

```go
options.Dashboards = []panel.Dashboard{{
    Key:   "fleet",
    Label: "Fleet overview",
    Icon:  "layout-dashboard", // optional, shown in the sidebar's Dashboards section
    Metrics: []panel.Metric{
        panel.ValueMetric("cars-out", "Cars out today", admin.Reservations, carsOut),
        panel.ValueMetric("completed", "Completed reservations", admin.Reservations, completed).Ranges(7, 30),
        panel.TrendMetric("reservations-per-day", "Reservations per day", admin.Reservations, "starts_at").Ranges(7, 14, 30),
        panel.PartitionMetric("cars-by-status", "Cars by status", admin.Cars, "status"),
        panel.ProgressMetric("utilization", "Utilization per location", admin.Cars, utilization),
    },
}}
```

Every metric card can be collapsed from its title, and the browser remembers it for each dashboard. A collapsed card
still counts its metric when the page loads.

## Value

A single whole number from your function, which receives the context, the signed-in user, the scoped query and a
`panel.Period`:

```go
func completed(ctx context.Context, _ *models.User, query *model.Builder[models.Reservation], period panel.Period) (int, error) {
    return query.WhereEq("status", "completed").
        WhereRaw("datetime(ends_at) >= datetime(?) AND datetime(ends_at) < datetime(?)",
            period.Start.Format(time.DateTime), period.End.Format(time.DateTime)).
        Count(ctx)
}
```

- `period.Start` is inclusive and `period.End` exclusive, both UTC midnights.
- With `.Ranges(7, 30)` the card gets a range picker. The period is the last N days, today included, and the panel
  calls your function a second time for the N days before, so the card can show the change.
- Without ranges the period is today and there's no comparison.

## Trend

The panel counts records per UTC day on a time or date column, over the chosen range, and draws a line. Ranges are
required.

## Partition

The panel counts records for each option of a `Select` or `Badge` field on the resource, one count query per option,
and leaves out options with no records.

## Progress

Bars of `value` out of `target` from your function, which receives the context, the signed-in user and the scoped
query, and returns `[]panel.Bar{{Label, Value, Target}}`.

## Ranges

- A range is a number of days between 1 and 365. The first one is the default.
- The page reads the choice from `?range_<metric key>=<days>`. Any other value falls back to the first range.

## Boot errors

A bad dashboard or metric key, two dashboards or two metrics on one dashboard with one key, a trend without ranges,
a range outside 1–365 or listed twice, a trend column that isn't a time or date, and a partition attribute that
isn't a `Select` or `Badge` field all stop the app at boot. An unknown dashboard is a 404.
