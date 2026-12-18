---
name: building-pulsar-panels
description: Builds Pulsar admin panels (resources, fields, policies, login) in this Laravel for Go app using the installed Pulsar version's docs. Use when adding or changing anything under the admin panel.
---

# Building Pulsar Panels

Pulsar is the admin panel package for Laravel for Go. It serves a shadcn/React UI through Inertia at `/admin` by
default. This app depends on a specific version of the package, and its Markdown docs ship with that version.

## 1. Consult the Installed Docs

Never guess a Pulsar API from memory or from other admin panels. Find the docs for this app's installed version:

```sh
.agents/skills/building-pulsar-panels/scripts/docs-path.sh
```

Read `<docs>/installation.md` first. It covers how the package is wired into `bootstrap/app.go`. Then open the guide
for the task:

| Topic | Guide |
| --- | --- |
| Adding the package, configuring it in `bootstrap/app.go`, removing the app's own login | `installation.md` |
| Sign-in, guest redirects, throttling, logout, shared props and the `Share` hook | `login.md` |
| Declaring resources: keys, fields, policies, scope, the list and detail pages, global search | `resources.md` |
| Every field constructor and setting, and which fields each setting applies to | `fields.md` |
| Breadcrumbs from parent links, collapsing relation cards, grouping them into tabs, creating from a card | `resources.md` |
| Dashboards and value, trend, partition and progress metrics | `dashboards.md` |
| Roles, permissions, teams, the team switcher, checklist and computed fields | `permissions.md` |
| The activity log, its resource and the activity card on a detail page | `activity.md` |
| Markdown fields and rendering them | `markdown.md` |
| Tags fields, their vocabulary and the tag filter | `tags.md` |
| Image, Images and File fields, uploads and serving files | `media.md` |
| Translatable text and Markdown fields | `translatable.md` |
| Exporting records to CSV or Excel and importing them back | `spreadsheets.md` |
| API tokens and the MCP server for agents | `mcp.md` |
| Built-in and custom tools that agents call | `tools.md` |
| The assistant side panel, its provider and conversations | `ai.md` |
| Live pages over Reverb and turning them off | `live.md` |
| Notifications, the bell, real time | `notifications.md` |

If a guide you need isn't in the table, check the docs directory listing. The table only names guides that ship with
the installed version.

## 2. Conventions

- Configure the panel in `configurePanel` in `bootstrap/app.go`. Don't copy panel routes into `routes/`.
- Keep the app's own `/login` and `/logout` routes removed once the panel signs admins in. Two login pages will
  compete.
- The `Gate` option decides who may enter the panel. Don't add a second admin check in a handler to override it.
- The `Share` hook adds props. It can't replace Pulsar's `panel`, `auth` or `navigation` props, so don't try.
- Validation and authorization run on the server for every path. Custom code must not write records in a way that
  skips them, and must not do what an admin couldn't do by clicking.
- Declare every field explicitly with its constructor (`panel.Text`, `panel.Number`, `panel.Select`, `panel.Date`,
  `panel.DateTime`, `panel.Decimal`, `panel.Color`, `panel.URL`, `panel.Badge`, `panel.BelongsTo`, `panel.HasMany`, `panel.MorphTo`, `panel.MorphMany`, `panel.Markdown`, `tags.Field`, `media.Image`, `media.Images`, `media.File`). Nothing is readable or
  writable through the panel unless it is declared.
- Point a relation at another resource with `panel.BelongsTo`, never with a `panel.Select` whose options repeat the
  tenant filter. The related resource's `Scope` and policies then decide what can be shown and picked. List a
  record's children with `panel.HasMany`, which needs that BelongsTo pointing back. Use `panel.MorphTo` and
  `panel.MorphMany` when a type column says which resource an id belongs to.
- Every resource needs a policy. `ViewAny` controls navigation and the list, `View`, `Update` and `Delete` control a
  record, and `Create` controls the create form.
- Tenant limits go in the resource's `Scope`, so every query carries them. Don't filter in handlers.
- Every column field sorts by default. Turn it off with `.Sortable(false)`; translatable, computed and relation
  fields never sort.
- Declare the default order with `OrderBy` on the resource or lens, never in a `Scope` or lens `Query`: a scope
  narrows rows and its order is dropped. Without `OrderBy` the default is `id` descending.
- To let admins narrow a list, mark a `Select`, `Badge`, `BelongsTo`, `Date` or `DateTime` field `.Filterable()`.
  Write a custom filter (`panel.SelectFilter`, `panel.BooleanFilter`, `panel.DateRangeFilter` in `Filters`) only
  when one column can't express it. Filters narrow the scoped query; never use one for tenant limits.
- For a saved, named view with its own query (overdue, expiring soon), add a `panel.Lens` to `Lenses` rather than a
  new resource over the same model.
- When a change has its own rules (a status transition, a side effect), add a `panel.Action` to `Actions` and call
  the app's existing domain function from `Run`. Use `Can` for "only when pending", mark it `Bulk` only if it makes
  sense on many records at once, and never edit status columns through the form.
- For numbers on the home page, add a `panel.Dashboard` to `Options.Dashboards`. Prefer `TrendMetric` and
  `PartitionMetric`, which count for you; write a `ValueMetric` or `ProgressMetric` function only for what they
  can't express, and build it on the query it's given so the scope applies.
- When the app uses the permission integration, check `permission.Allow(ctx, user, "view cars")` in policies
  rather than a role name, and keep tenant limits in `Scope`, read from `panel.TeamID(ctx)`. Declare new roles in
  the `permission.Config`, never by inserting rows.
- When the app uses the activity integration, observe each logged model with `activity.Observe` and pass its
  resource to `activity.Install`. Never write to `activity_log` by hand or log panel writes from a handler; the panel
  logs them, and the Activity resource is read-only by design.
- Never bypass the panel's checks from custom code. Use the resource's `Read` and `Update`, which run the same policies.
- Match the sibling code in this app before adding a new pattern.

## 3. Verify

1. Run the app's tests: `go test ./...`, or a filter such as `go test ./tests/feature -run Panel`.
2. Smoke-check the running app. Sign in with an admin account at `{prefix}/login`, then load `{prefix}`. The page
   component should be `Panel/Dashboard`, and the page should load `/vendor/panel/app.js`.

Only report the work as done after the tests pass and the smoke check renders the expected page.
