# Panel protocol, v0

This folder is the contract between the Pulsar backends (`pulsar-go`, `pulsar-rust`) and `pulsar-ui`. Every
Inertia page the panel renders has a JSON Schema here, and every schema has an example built from the demo fleet's
seed data.

| Page component | Schema | Example |
|---|---|---|
| `Panel/Login` | `login.schema.json` | `examples/Panel-Login.json` |
| `Panel/Dashboard` | `dashboard.schema.json` | `examples/Panel-Dashboard.json` |
| `Panel/ResourceIndex` | `resource-index.schema.json` | `examples/Panel-ResourceIndex.json` |
| `Panel/ResourceDetail` | `resource-detail.schema.json` | `examples/Panel-ResourceDetail.json` |
| `Panel/ResourceForm` | `resource-form.schema.json` | `examples/Panel-ResourceForm.json` |
| `Panel/Lens` | `lens.schema.json` | `examples/Panel-Lens.json` |
| `Panel/Tokens` | `tokens.schema.json` | `examples/Panel-Tokens.json` |

`shared.schema.json` holds the props every page receives. `field.schema.json` holds the field descriptor plus the
shared definitions: timestamp, field values, select options and resource metadata.

## Rules

- **Timestamps** are RFC 3339 in UTC with a `Z` suffix, to the second (`2026-12-07T09:00:00Z`). Any field value
  that starts like a timestamp must have exactly that form. Dates without a time are `YYYY-MM-DD`. Backends format
  these themselves and never pass a database string through.
- **Comparisons** between Go and Rust use parsed JSON values, never bytes. Rust escapes `/` as `\/`.
- **Shared props are open.** Apps may add their own keys through the panel's share hook. The panel's own keys
  (`panel`, `auth`, `navigation`) always win.

## Types

`pulsar-ui/src/protocol.ts` is generated from these schemas. After changing a schema, run
`npm run protocol:types` in `pulsar-ui`. A test fails while the generated file is out of date.

**Routes** (identical in Go and Rust). `{p}` is the normalized prefix; `{key}` is a resource's URI key, such as
`cars`.

| Method | Path | Name | Result |
|---|---|---|---|
| GET | `{p}/login` | `panel.login` | `Panel/Login`; a signed-in user is redirected to `{p}` |
| POST | `{p}/login` | | Redirect to the intended URL (only if it is under `{p}`), otherwise `{p}` |
| POST | `{p}/logout` | `panel.logout` | Redirect to `{p}/login` |
| GET | `{p}` | `panel.home` | `Panel/Dashboard`, the first dashboard; `?range_<metric>=` |
| GET | `{p}/dashboards/{key}` | | `Panel/Dashboard`, that dashboard; same params |
| POST | `{p}/team` | | switches the current team, then redirects to `{p}` |
| GET | `{p}/resources/{key}` | `panel.index` | `Panel/ResourceIndex`; `?search=&page=` and filter params |
| GET | `{p}/resources/{key}/lenses/{lens}` | | `Panel/Lens`; same params as the index |
| GET | `{p}/resources/{key}/new` | `panel.create` | `Panel/ResourceForm`, mode `create` |
| POST | `{p}/resources/{key}` | `panel.store` | Redirect to the detail page, flash `toast` |
| GET | `{p}/resources/{key}/{id}` | `panel.show` | `Panel/ResourceDetail` |
| GET | `{p}/resources/{key}/{id}/edit` | `panel.edit` | `Panel/ResourceForm`, mode `edit` |
| PUT | `{p}/resources/{key}/{id}` | `panel.update` | Redirect to the detail page, flash `toast` |
| DELETE | `{p}/resources/{key}/{id}` | `panel.destroy` | Redirect to the index, flash `toast` |
| POST | `{p}/resources/{key}/actions/{action}` | | Redirect back, flash `toast`; see Actions |
| GET | `{p}/resources/{key}/export/{format}` | | `csv` or `xlsx` file, index params; see Export and import |
| POST | `{p}/resources/{key}/import` | | multipart `file`; redirect to index, flash `toast`; see Export and import |

Error responses:
- An unknown `{key}`, a missing record, or a policy that denies as not found → 404.
- Any other policy denial → 403.
- Validation failures redirect back with Inertia `errors`, which hold the first message per attribute. A JSON request
  gets a `422` whose `errors` hold every message per attribute, as a list.

**Shared props** (every panel page, including Login):
- `panel`: `{name, path, tokens_url, ai_url}`. `name` comes from the `Name` option and defaults to `"Admin"`.
  `tokens_url` is `{p}/tokens` when MCP is enabled, otherwise `null`. `ai_url` is `{p}/ai` when an AI provider is
  installed, otherwise `null`; see `ai.md`.
- `auth`: `{user: {id, name, email} | null}`
- `navigation`: `[{key, label, href}]`. It lists only resources whose `ViewAny` allows the user, and is `[]` for
  guests.
- `notifications`: `{url, channel, unread, poll_seconds}` for a signed-in user, `null` for guests and when
  notifications are off. `url` is `{p}/notifications`, `channel` the user's private channel name without the `private-`
  prefix (`panel.notifications.{user id}`), `unread` the user's unread count, `poll_seconds` how often the UI polls
  while it has no live connection (default 15). See Notifications.
- App additions from the hook. Pulsar's own keys win on a clash.

**Field descriptor:**

```
{
  attribute,
  label,
  component: "text" | "number" | "select" | "datetime" | "date" | "decimal" | "color" | "badge"
           | "belongs_to" | "has_many" | "morph_to" | "morph_many" | "checklist" | "markdown" | "tags"
           | "image" | "images" | "file",
  required: bool,
  min?, max?, suffix?, grouped?, places?, rendered?,
  accept?: [mime type], max_size?, max_files?, upload_url?,
  options?: [{value, label}],
  resource?, locked?,
  types?: [{value, resource, label}],
  map?: {value: "success" | "info" | "warning" | "danger" | "neutral"},
  visibility: {index, detail, form}
}
```

- `max` on a text field is a length limit.
- Numbers display as plain digits (a year reads `2026`). `grouped: true` adds the reader's thousands separators
  (`8,250 mi`).
- `date` values are calendar days written `YYYY-MM-DD`, with no time or zone. They are editable.
- `datetime` fields are read-only (`visibility.form == false`). Their values are contract timestamps.
- `decimal` values are strings (`"4.92"`), so precision survives JSON. `places` is the most digits allowed after
  the point. `min` and `max` are strings.
- `color` values are lowercase `#rrggbb`.
- `url` values are absolute `http` or `https` addresses (`The :attribute field must be a valid URL.` otherwise);
  the descriptor's `link_text` (string or null) is shown instead of the address.
- `badge` values are strings, shown with the variant `map` gives them. Unmapped values are `neutral`. Badges are
  display-only.
- `belongs_to` names the related resource in `resource`. On index and detail its value is
  `{id, title, href}`. `title` and `href` are `null` when the related record is outside the user's scope, and
  `href` alone is `null` when the user may not view it. On forms the value is the id, `options` lists what the
  user may pick, and `locked: true` means the form came from the parent's "Create" button and the UI shows the
  value read-only.
- `morph_to` lists its allowed targets in `types`. Its value is `{type, id, title, href}` with the same `null`
  rules. It is never on a form.
- `has_many` and `morph_many` show on detail only. Their rows come as a relation index (below).

**Page props:**
- `Panel/ResourceIndex`:
  - `resource: {key, label, singular_label, can_create}`
  - `fields`: those visible on the index
  - `rows: [{id, values, can: {view, update, delete}}]`
  - `pagination: {page, per_page, total, last_page}`
  - `search`
  - `sort: {field, direction, label, default, default_field, default_direction}`: the effective order, never `null`
    (see **Sorting**)
  - Default order is the resource's declared order, then `id` descending. `per_page` is 25.
  - `export_url`: `{p}/resources/{key}/export`, or `null` without the spreadsheet integration.
  - `import_url`: `{p}/resources/{key}/import`, or `null` without the integration or when `create` is refused.
  - A lens page carries both as `null`: lenses don't export or import.
- `Panel/ResourceDetail`: `resource`, `fields` (those visible on detail), and
  `record: {id, title, values, can: {update, delete}}`. `title` is the resource's title for the record
  (default `"{singular} #{id}"`).
  - `relations`: one relation index per `has_many` or `morph_many` field, keyed by its attribute. A card that is
    neither collapsed nor in a tab is a deferred prop. A collapsed card and every tabbed card are optional props the
    client asks for with a partial reload when the card or tab opens. Each index is
    `{resource, fields, rows, pagination, search, sort, create_href}`. `per_page` is 10. The fields leave out the one
    pointing back at the parent. Search and paging are partial reloads with `<attribute>_search` and
    `<attribute>_page`. `create_href` is `null` when the user may not create the related resource.
- `Panel/ResourceForm`: `resource`, `mode`, `fields` (those visible on the form), `values`, and
  `action: {method, url}`.
- `Panel/Login`: shared props only.
- `Panel/Dashboard`: shared props only for now. Plan 4 adds cards.

**Validation messages.** These are Pulsar's own text, identical in both languages. `{label}` is the field label in
lower case.

| Rule | Message |
|---|---|
| required | `The {label} field is required.` |
| text `max` | `The {label} field must not be longer than {max} characters.` |
| number `min` | `The {label} field must be at least {min}.` |
| number `max` | `The {label} field must not be greater than {max}.` |
| select | `The selected {label} is invalid.` |
| unique | `The {label} has already been taken.` |
| type | `The {label} field must be a whole number.` / `… must be a text value.` (wrong type) |
| login failure | `email`: `These credentials do not match our records.` |
| login throttle | `email`: `Too many login attempts. Please try again in {seconds} seconds.` |

**Login throttle.** 5 failed attempts per minute, keyed by lower-cased email plus IP. A success clears the count.

**Filters** (index and lens pages). `filters` lists every filter the resource declares, in order, as
`{key, label, kind, options?, value}`. `kind` is `select`, `boolean` or `date_range`, and only `select` has
`options`. The query params are:

- `filter_<key>=<value>` for a select
- `filter_<key>=1` for a boolean
- `filter_<key>_from=YYYY-MM-DD` and `filter_<key>_to=YYYY-MM-DD` for a date range

`value` reports what was applied: the select value, `true`, `{from, to}` with either side `null`, or `null` when the
filter is inactive. A value outside a select's options, a boolean other than `1`, a date that isn't `YYYY-MM-DD` and
an unknown `filter_*` key are all ignored. A date range on a timestamp column includes the whole `to` day.

**Sorting** (index, lens and relation indexes). Every field descriptor carries `sortable: boolean`, and the page
carries `sort: {field, direction, label, default, default_field, default_direction}`. It applies in four
places:

- the index, with `sort=<attribute>&direction=asc|desc`
- a lens, with the same params and the same rules
- a relation card, with `<relation>_sort=<field attribute>&<relation>_direction=asc|desc`, as a partial reload like
  its search. `<relation>` is the relation field's attribute, so `vehicles_sort=mileage` sorts the `vehicles` card by
  its `mileage` field.
- export, which honours `sort` and `direction` the same way. With no `sort` param it follows the effective order,
  which is the default order

`sort` is the effective order and is never `null`. `label` is the declared field's own label (`Mileage`), with no
direction. `id` is `Newest first` or `Oldest first`, and a column with no declared field uses the column name in
sentence case. `default` is `true` when the order is the default and `false` when the visitor chose it. `default_field`
and `default_direction` are the default order's first column and direction. They are always present and equal `field`
and `direction` when `default` is `true`, so a client showing a chosen sort still knows the default it returns to. A
client marks the sorted column from `field` and `direction` in both cases. When the sorted column isn't shown, or is
shown but not sortable, the footer names the order: `id` gives `· Newest first` or `· Oldest first`, and any other
column gives `· Sorted by <label>, ascending` or `· Sorted by <label>, descending`. Clicking the default column's
heading while another column is sorted returns to the default; while it shows, a click toggles between the opposite
of `default_direction` and the default. Any other heading cycles ascending, descending, then back to the default.

A relation index reports the related resource's default order, the same as that resource's own index, except that
it skips a default column that is the card's own hidden foreign key, or a morph-many card's morph type or id column, which
hold the same value on every row.

A scope narrows rows and never orders them: any order a scope adds is always replaced, so `sort` always reports the
order the rows are really in. With no chosen sort the order is the lens's default (on a lens) or the resource's default,
then `id` descending as the tiebreak, omitted when any default column is `id`. With nothing declared, `sort` is `{field:
"id", direction: "desc", label: "Newest first", default: true, default_field: "id", default_direction: "desc"}`, and
`id` ascending is labelled `Oldest first`. A chosen sort replaces every other order (scope, resource default, lens
default) and `id` descending follows, so rows with equal values keep a stable order. An unknown field, a field with
`sortable: false`, a field hidden from the index, a missing `direction` and a direction other than `asc` or `desc` are
all ignored: the default order applies and `sort.default` is `true`. `belongs_to` sorts by its foreign-key column, and
`select` and badge fields by the stored value, not the option label. Declared order columns must be model columns.
Sorting runs inside the same policy, scope, search and filter query, so it never changes which rows are visible. Search
escapes `%`, `_` and `!` with `!`, an empty search adds no condition, and a repeated URL param uses its first value. The
AI/MCP list tool and global search follow the default order. Returning to the default removes `sort` and `direction` (or
`<relation>_sort` and `<relation>_direction`) from the URL.

`sortable` defaults to `true` for every kind that reads one column (text, textarea, number, date, datetime, select,
boolean, `belongs_to` and the like). It is `false` for kinds with no column (`has_many`, `morph_many`, `morph_to`,
computed fields, file and media fields, tags) and for translatable fields, whose column holds JSON, and a resource can
turn it off for any other field.

The flag appears on every descriptor, including form and action descriptors and fields hidden from the index. It
means "this field can sort when it is shown as an index column". Clients read it only on index columns.

**Lenses.** `lenses` lists `{key, label, href}` links to the resource's lenses. A lens page carries the index
payload plus `lens: {key, label}`. An unknown lens is a 404, and a lens needs the same `ViewAny` as the index.

**Actions** (index, lens and detail pages). `actions` lists every action the resource declares, in order, as
`{key, label, bulk, destructive, confirm, fields}`. `fields` are form field descriptors, and `confirm` is a string or
`null`. Each row's `can.actions`, and the detail record's `can.actions`, list the keys of the actions the user may
run on that record.

Running an action posts `ids` (a list of record ids) and the field values. In order:

1. An unknown resource or action → 404.
2. No ids, or more than 100 → `errors.ids`: `Select at least one record.` / `Select at most 100 records.`
3. More than one id for an action that isn't bulk → `errors.ids`: `{label} runs on one record at a time.`
4. The fields are validated as a form's are, and failures redirect back with `errors`.
5. Each id, in the order given: a record outside the scope, or one the View policy hides, fails as `not found`;
   one the action refuses fails as `not allowed`; otherwise the action runs.

For a single id, field errors from the run itself redirect back as `errors`, and nothing is flashed. Otherwise the
run redirects back and flashes `toast`:

- every record done: `{label}: done.` for one record, `{label}: {n} done.` for more
- some failed: `{label}: {done} of {n} done.` followed by up to three failures, each as
  ` {Singular} #{id}: {reason}.`, then ` And {m} more.` A failure's reason is `not found`, `not allowed`, or the
  first message of its field errors without its final full stop.

**Dashboards.** `Panel/Dashboard` carries `dashboard` (`{key, label}`, or `null` when the panel has none),
`dashboards` (`[{key, label, href}]`) and `metrics`. An unknown dashboard key is a 404. A metric belongs to a
resource: it counts only records in that resource's scope, and it's left out when the resource's `ViewAny` denies
the user. Every metric has `key`, `label` and `kind`:

- `value`: `value` and `previous` (whole numbers), `range` and `ranges`. Without ranges, `previous` and `range` are
  `null`, `ranges` is `[]`, and the period is today.
- `trend`: `points` (`[{date, value}]`, one per UTC day of the range, oldest first, ending today), `total`, `range`
  and `ranges`.
- `partition`: `slices` (`[{value, label, count}]`), one per option of the field that has records, in option order.
- `progress`: `bars` (`[{label, value, target}]`).

`ranges` is `[{value, label}]` in days, labelled `Today` for 1 and `Last {n} days` otherwise. The param
`range_<metric key>=<days>` picks one. Any other value is ignored, and the first range applies. A period of N days
runs from UTC midnight N−1 days ago to UTC midnight tomorrow; the previous period is the N days before it.

**Checklists.** A `checklist` field is a multi-value field that isn't a column. Its `options` may carry a `group`,
which forms and detail pages use to group them. Its value in rows, records and form values is an array of option
values, and a form posts an array. Every posted value must be one of the options; anything else is a 422 on the
field.

**Markdown.** A `markdown` field's column holds Markdown source. Form values are the source. On detail pages,
when `rendered` is `true`, the value is HTML the server rendered and sanitised (no raw HTML, no unsafe links), and
the UI inserts it as HTML. When `rendered` is `false` the value is the source, shown as text. The markup of rendered
HTML comes from each backend's Markdown renderer and may differ between backends in attributes and whitespace; the
text and structure don't.

**Tags.** A `tags` field is a multi-value field that isn't a column. Its value is an array of tag names and a form
posts an array of names. `options` are suggestions, not a limit: any name may be posted. The server trims names,
drops empty ones and repeats, and answers 422 on the field when a name is longer than 50 characters
(`Each tag may not be longer than 50 characters.`) or there are more than 20 (`There may not be more than 20
tags.`).

**Media.** `image`, `images` and `file` fields aren't columns. Their value is a list of
`{id, name, size, mime_type, url, thumbnail_url}`: `url` and `thumbnail_url` are panel paths that serve the file only
to a user who may view the record, and `thumbnail_url` is `null` for anything but an image field. `image` and `file`
hold at most one item; `images` at most `max_files`. `accept` lists the MIME types allowed (empty: any) and `max_size`
is in bytes.

Files are uploaded before the form is saved: the UI posts each one as multipart `file` to the field's `upload_url`,
with the `X-XSRF-TOKEN` header, and gets `{token, name, size, mime_type}` back. The server judges the type from the
file's bytes, not its name, and answers 422 with `errors.file` (`The file field must be a file of type: pdf.`,
`The file field must not be greater than 10240 kilobytes.`, `The file field is required.`) or 403 when the user
can't write that resource or field. A form then posts the field as a list of `{"id": n}` (keep) and
`{"upload": "token"}` (add). Saving keeps the listed media in order, deletes the rest and attaches the uploads, in
the record's transaction. A token that isn't the user's, was made for another field or expired (24 hours), or an
id that isn't already the record's, is `The selected {label} is invalid.`; too many items is
`The {label} field must not have more than {n} items.`

**Teams.** When the panel has teams, every page shares `team`: `{current: {id, label} | null, options: [{id,
label}]}`, ids as strings. Without teams, or for a guest, `team` is `null`. The current team is kept in the
session and re-checked against the options on every request; one that's no longer an option falls back to the
first. `POST {p}/team` with `{team: "<id>"}` switches and redirects to `{p}`. An id that isn't an option is a 422
on `team`.

## Export and import

Both need the spreadsheet integration; without it the routes answer 404.

- **Export** downloads every record the index shows for its `search`, `filter_*`, `sort` and `direction` params,
  across all pages, in the effective index order (the default order when no `sort` param is given), leaving out
  records whose `view` policy refuses. The file is `{key}.csv` or `{key}.xlsx`. Its header row is
  `id` and then each column field visible on the detail page, by attribute. Cells hold stored values: integers for
  number and belongs-to fields, `YYYY-MM-DD` for dates, ISO 8601 UTC for datetimes, text otherwise. In CSV, text
  starting with `=`, `+`, `-`, `@`, a tab or a carriage return gets a leading `'`.
- **Import** reads a CSV or XLSX file (at most 5 MiB and 1,000 rows). Headers are `id` and editable column fields'
  attributes; other known columns are ignored and unknown ones are an error. A row with an `id` updates that record
  (scope, `update` policy, only the given columns); a row without one creates a record (`create` policy, `defaults`,
  every field). Rows go through the form's validation in one transaction: any failure saves nothing and redirects back
  with `errors.import`: one message holding one problem per line, such as `Row 3: The vin field is required.` (at most
  20 lines, then `…and {n} more.`). Success redirects to the index with `toast` `Imported {n} {name}.`

## API tokens and MCP

Only when MCP is enabled. See `mcp.md` for the MCP endpoint itself.

| Method | Path | Answer |
|---|---|---|
| GET | `{p}/tokens` | `Panel/Tokens`: the signed-in admin's tokens, newest first, and `mcp_url` |
| POST | `{p}/tokens` | `{name}` (required, at most 60 characters); redirect back, flash `token` with the plain token |
| DELETE | `{p}/tokens/{id}` | revoke one of the admin's own tokens (another admin's is a `404`); redirect back |
| POST | `{p}/mcp` | MCP over Streamable HTTP, authenticated by `Authorization: Bearer <token>` |

## Notifications

On by default; `notifications` in the shared props is `null` when they are off, and then the endpoints answer `404`.
Every endpoint needs a signed-in admin who passes the panel gate, and is scoped to that user's own notifications. All
answer JSON; writes take the XSRF header like the other panel JSON writes.

| Method | Path | Answer |
|---|---|---|
| GET | `{p}/notifications` | `{unread, notifications}`: the newest 50, newest first (`notifications.schema.json`) |
| POST | `{p}/notifications/{id}/read` | mark one read; `{unread}` |
| POST | `{p}/notifications/read` | mark all read; `{unread}` |
| DELETE | `{p}/notifications/{id}` | delete one; `{unread}` |
| DELETE | `{p}/notifications` | delete all; `{unread}` |

An `{id}` that is unknown or belongs to another user answers `404`, never `403`.

A notification:

```json
{"id": "9b2e6c0e-5c1f-4c55-a3f2-3a8a1d3c7e10", "message": "Import finished", "icon": "check-circle", "type": "success",
 "action": {"label": "View", "url": "/admin/resources/cars", "new_tab": false},
 "team": null, "read": false, "created_at": "2026-12-07T10:00:00Z"}
```

- `type` is `info`, `success`, `warning` or `error`. `action` and `team` are `null` when absent; `team` is
  `{id, label}`.
- `created_at` is RFC 3339 UTC with a `Z` suffix, to the second.
- The inbox is one per user across all teams.

**Real time.** With live props on, a user may join the private channel `private-panel.notifications.{user id}`
(authorized at `{p}/broadcasting/auth`, own id only). The server names it in the shared prop's `channel`, using the
same id it authorizes and broadcasts to, so the UI never builds the name from `auth.user`. After storing a
notification the backend broadcasts the event `panel.notified` with an empty payload; the UI then re-fetches
`GET {p}/notifications`. Polling covers every case where the socket isn't connected.

## Global search

`GET {p}/search?q=...` answers JSON for signed-in admins:

```json
{"query": "flt-0004", "groups": [{"resource": {"key": "cars", "label": "Cars"},
  "results": [{"id": 4, "title": "2024 Tesla Model 3 · FLT-0004", "href": "/admin/resources/cars/4"}]}]}
```

- `q` is trimmed; under two characters the answer has no groups.
- A resource takes part when the admin passes its `view_any`, it has searchable fields and it doesn't opt out. Its
  scope applies, and a record appears only if its `view` policy allows.
- At most 5 results per resource, in the resource's default order (newest first unless `OrderBy`/`order_by` declares
  another); groups in navigation order; empty groups are left out.
