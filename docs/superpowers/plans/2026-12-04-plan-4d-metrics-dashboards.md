# Plan 4d: Metrics and Dashboards Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.
> Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Value, trend, partition and progress metrics on one or more dashboards, in both packages, the UI and the
contract, proven by the demo's "Fleet overview".

**Architecture:**
- A dashboard holds metrics. Each metric belongs to a resource and is computed from that resource's scoped query.
- It's shown only when the resource's ViewAny allows.
- Ranges come from `range_<key>` query params.

**Tech Stack:** Laravel Go v0.2.0, Laravel Rust 0.2.0, React and Inertia v3, JSON Schema and ajv, conformance.

**Spec:** `docs/superpowers/specs/2026-12-04-plan-4d-metrics-dashboards-design.md`

## Global Constraints

- Work on `main`.
- Code uses the neutral `panel` name.
- Code has no comments.
- No single-letter names, except Go's `t` and `fake`.
- Use guard clauses, and split ternaries across lines.
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Every metric query starts from the resource `Scope`, and is hidden unless `ViewAny` allows.
- Go and Rust payloads are identical, and conformance compares them.

## Review Focus

1. **A coordinator's metrics.** Acme's coordinator must see only Acme counts in every metric kind. Tested in Tasks 2
   and 3.
2. **A user the resource's ViewAny denies.** That metric is absent, and the page is still 200. Tested in Tasks 2
   and 3.
3. **A bogus range param** (`range_completed=999`, `abc`). The first range applies. Tested in Tasks 2 and 3.
4. **Trend days with no records.** Expect zero points; the count of points equals the range, and the last point is
   today. Tested in Tasks 2 and 3.
5. **An unknown dashboard key** gives a 404, and a panel without dashboards renders `dashboard: null`. Tested in
   Tasks 2 and 3.

---

### Task 1: Contract

- `dashboard.schema.json` gains:
  - `dashboard` (object or null), `dashboards` and `metrics`, all required.
  - A `metric` `oneOf` by `kind`, defined in `field.schema.json`'s `$defs`.
- New example `examples/Panel-Dashboard.json` with one metric of each kind.
- README: routes, range params, metric rules.
- Regenerate `protocol.ts`; add tests to `protocol.test.ts`:
  - The example validates.
  - A trend without `points` is rejected.
  - An unknown `kind` is rejected.
  - A dashboard without `metrics` is rejected.
- Backends send `dashboard: null, dashboards: [], metrics: []`, so captures stay valid.
- Commit: `feat(contract): dashboards and metrics`.

### Task 2: Go

- Package:
  - `dashboards.go`: `Dashboard`, `Metric` (an interface), `ValueMetric`, `TrendMetric`, `PartitionMetric`,
    `ProgressMetric`, `Period`, `Bar`, ranges, boot validation.
  - `Options.Dashboards`.
  - Routes `GET {p}` and `GET {p}/dashboards/{key}`.
- Package tests (boot errors):
  - Bad key.
  - Duplicate dashboard key.
  - Duplicate metric key.
  - Trend without ranges.
  - Range 0 or 400.
  - Repeated range.
  - Trend column not a time column.
  - Partition attribute not a Select or Badge field.
- Demo: `admin/dashboards.go` with the five-plus-one metrics from the spec, registered in `bootstrap`.
- Demo tests (`tests/feature/panel_dashboard_test.go`):
  - `TestHomeShowsTheFleetOverview`: `dashboard.key` is `fleet` and the metric keys are in order.
  - `TestCarsOutCountsActiveReservationsToday`: create an active reservation spanning now; the value grows by 1.
  - `TestCompletedComparesWithThePreviousPeriod`: create completed reservations ending 2 days ago (×2) and 10 days
    ago (×1). With `range_completed=7`, value and previous include them.
  - `TestTrendHasOnePointPerDayEndingToday`: with `range_reservations-per-day=14`, there are 14 points, the last
    dated today, and a reservation created today counts.
  - `TestBogusRangeFallsBackToTheFirst`: `range_completed=999` gives range 7.
  - `TestPartitionCountsCarsByStatus`: the coordinator sees only Acme counts (5 cars in total).
  - `TestUtilizationIsPerLocationInScope`: the coordinator sees Acme's three locations only.
  - `TestMetricsHideWhenTheResourceIsDenied`: a non-admin executive passing a test gate sees an empty `metrics`.
  - `TestUnknownDashboardIsNotFound`.
  - `TestPanelWithoutDashboardsRendersNull`.
- Docs (`docs/dashboards.md`) and the skill.
- Commit: `feat(pulsar-go): dashboards with value, trend, partition and progress metrics`.

### Task 3: Rust

- Mirrors Task 2:
  - `src/dashboard.rs` and `PanelServiceProvider::dashboard`.
  - The routes.
  - Demo `src/admin/dashboards.rs` registered in `app.rs`.
  - `tests/panel_dashboard.rs`, matching Task 2's tests, including boot errors through test-only definitions.
  - Docs and the skill.
- Conformance stays identical.
- Commit: `feat(pulsar-rust): dashboards with value, trend, partition and progress metrics`.

### Task 4: UI

- `pages/Panel/Dashboard.tsx` and `components/metrics/*` (value, trend, partition, progress).
- Tests:
  - Each kind renders its numbers.
  - A value shows `+50%` for 3 against 2, and `—` against 0.
  - The trend SVG has one point per day.
  - Changing a range visits with `range_<key>` and `only: ['metrics']`, keeping other range params.
  - Tabs show only with two or more dashboards.
  - The empty state.
- Build and bundle test.
- Commit: `feat(pulsar-ui): dashboard cards for value, trend, partition and progress metrics`.

### Task 5: Conformance and closing

- Scenarios:
  - `fleet-dashboard`
  - `fleet-dashboard-coordinator`
  - `fleet-dashboard-range`
  - `fleet-dashboard-bogus-range`
  - `dashboard-unknown`
- `admin-dashboard` gets its schema.
- Reinstall skills; run every suite and smoke.
- Commit: `test(conformance): dashboards in both languages`.
