---
name: building-pulsar-panels
description: Builds Pulsar admin panels (resources, fields, policies, login) in this Laravel for Rust app using the installed Pulsar version's docs. Use when adding or changing anything under the admin panel.
---

# Building Pulsar Panels

Pulsar is the admin panel crate for Laravel for Rust. It serves a shadcn/React UI through Inertia at `/admin` by
default. This app depends on a specific version of the crate, and its Markdown docs ship with that version.

## 1. Consult the Installed Docs

Never guess a Pulsar API from memory or from other admin panels. Find the docs for this app's installed version:

```sh
.agents/skills/building-pulsar-panels/scripts/docs-path.mjs
```

Read `<docs>/installation.md` first. It covers how the crate is wired into `src/app.rs`. Then open the guide for the
task:

| Topic | Guide |
| --- | --- |
| Adding the crate, configuring the provider in `src/app.rs`, `replacing_inertia` | `installation.md` |
| Sign-in, guest redirects, throttling, logout, shared props and the `share` hook | `login.md` |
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

- Configure the panel in `PanelServiceProvider` in `src/app.rs`. Don't copy panel routes into `src/routes/`.
- Keep the app's own `/login` and `/logout` routes removed once the panel signs admins in. Two login pages will
  compete.
- Keep `replacing_inertia::<HandleInertiaRequests>()` on the provider, or the panel won't boot.
- Declare every field explicitly with its constructor (`Field::text`, `Field::number`, `Field::select`,
  `Field::date`, `Field::datetime`, `Field::decimal`, `Field::color`, `Field::url`, `Field::badge`, `Field::belongs_to`, `Field::has_many`, `Field::morph_to`, `Field::morph_many`, `Field::markdown`, `panel::tags::field`, `panel::media::image`, `panel::media::images`, `panel::media::file`). Nothing
  is readable or writable through the panel unless it is declared.
- Point a relation at another resource with `Field::belongs_to::<R>`, never with a `Field::select` whose lookup
  repeats the tenant filter. The related resource's `scope` and policies then decide what can be shown and picked.
  List a record's children with `Field::has_many::<R>`, which needs that `belongs_to` pointing back. Use
  `Field::morph_to` and `Field::morph_many` when a type column says which resource an id belongs to.
- Every resource implements `view_any`, `view`, `update`, `delete` and `create`. `view_any` controls navigation and
  the list, and the others control a record or the create form.
- Tenant limits go in the resource's `scope`, so every query carries them. Don't filter in handlers.
- Every column field sorts by default. Turn it off with `.sortable(false)`; translatable, computed and relation
  fields never sort.
- Declare the default order with `order_by` on the resource or lens, never in `query()`, `scope` or a lens query: a
  scope narrows rows and its order is dropped. Without `order_by` the default is `id` descending.
- To let admins narrow a list, call `.filterable()` on a `select`, `badge`, `belongs_to`, `date` or `datetime`
  field. Write a custom filter (`Filter::select`, `Filter::boolean`, `Filter::date_range` from `filters()`) only
  when one column can't express it. Filters narrow the scoped query; never use one for tenant limits.
- For a saved, named view with its own query (overdue, expiring soon), return a `Lens` from `lenses()` rather than
  a new resource over the same model.
- When a change has its own rules (a status transition, a side effect), return an `Action` from `actions()` and call
  the app's existing domain function from its run function. Use `.can` for "only when pending", mark it `.bulk()`
  only if it makes sense on many records at once, and never edit status columns through the form.
- For numbers on the home page, register a `panel::Dashboard` with `.dashboard(...)`. Prefer `Metric::trend` and
  `Metric::partition`, which count for you; write a `Metric::value` or `Metric::progress` function only for what
  they can't express, and build it on the query it's given so the scope applies.
- When the app uses the permission integration, check `panel::permission::access::<C>(user, "view cars")` in
  abilities rather than a role name, and keep tenant limits in `scope`, read from `panel::team_id()`. Declare new
  roles in the `Permissions` config, never by inserting rows.
- When the app uses the activity integration, implement `ActivityModel` for each logged model with
  `panel::activity::options::<R>()` and `annotate::<C>()`, and list its resource in `Activity::subjects`. Never
  write to `activity_log` by hand or log panel writes from a handler; the panel logs them, and the Activity resource
  is read-only by design.
- Never bypass the panel's checks from custom code. Use `panel::read` and `panel::update`, which run the same policies.
- The `gate` decides who may enter the panel. Don't add a second admin check in a handler to override it.
- The `share` hook adds props. It can't replace Pulsar's `panel`, `auth` or `navigation` props, so don't try.
- Validation and authorization run on the server for every path. Custom code must not write records in a way that
  skips them, and must not do what an admin couldn't do by clicking.
- Match the sibling code in this app before adding a new pattern.

## 3. Verify

1. Run the app's tests: `cargo test`, or a filter such as `cargo test panel`.
2. Smoke-check the running app. Sign in with an admin account at `{prefix}/login`, then load `{prefix}`. The page
   component should be `Panel/Dashboard`, and the page should load `/vendor/panel/`.

Only report the work as done after the tests pass and the smoke check renders the expected page.
