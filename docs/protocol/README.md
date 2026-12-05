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
| GET | `{p}` | `panel.home` | `Panel/Dashboard` |
| GET | `{p}/resources/{key}` | `panel.index` | `Panel/ResourceIndex`; `?search=&page=` |
| GET | `{p}/resources/{key}/new` | `panel.create` | `Panel/ResourceForm`, mode `create` |
| POST | `{p}/resources/{key}` | `panel.store` | Redirect to the detail page, flash `toast` |
| GET | `{p}/resources/{key}/{id}` | `panel.show` | `Panel/ResourceDetail` |
| GET | `{p}/resources/{key}/{id}/edit` | `panel.edit` | `Panel/ResourceForm`, mode `edit` |
| PUT | `{p}/resources/{key}/{id}` | `panel.update` | Redirect to the detail page, flash `toast` |
| DELETE | `{p}/resources/{key}/{id}` | `panel.destroy` | Redirect to the index, flash `toast` |

Error responses:
- An unknown `{key}`, a missing record, or a policy that denies as not found → 404.
- Any other policy denial → 403.
- Validation failures redirect back with Inertia `errors`, which hold the first message per attribute.

**Shared props** (every panel page, including Login):
- `panel`: `{name, path}`. `name` comes from the `Name` option and defaults to `"Admin"`.
- `auth`: `{user: {id, name, email} | null}`
- `navigation`: `[{key, label, href}]`. It lists only resources whose `ViewAny` allows the user, and is `[]` for
  guests.
- App additions from the hook. Pulsar's own keys win on a clash.

**Field descriptor:**

```
{
  attribute,
  label,
  component: "text" | "number" | "select" | "datetime" | "date",
  required: bool,
  min?, max?, suffix?, grouped?,
  options?: [{value, label}],
  visibility: {index, detail, form}
}
```

- `max` on a text field is a length limit.
- Numbers display as plain digits (a year reads `2026`). `grouped: true` adds the reader's thousands separators
  (`8,250 mi`).
- `date` values are calendar days written `YYYY-MM-DD`, with no time or zone. They are editable.
- `datetime` fields are read-only (`visibility.form == false`). Their values are contract timestamps.

**Page props:**
- `Panel/ResourceIndex`:
  - `resource: {key, label, singular_label, can_create}`
  - `fields`: those visible on the index
  - `rows: [{id, values, can: {view, update, delete}}]`
  - `pagination: {page, per_page, total, last_page}`
  - `search`
  - Order is `id` descending. `per_page` is 25.
- `Panel/ResourceDetail`: `resource`, `fields` (those visible on detail), and
  `record: {id, values, can: {update, delete}}`.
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
| type | `The {label} field must be a whole number.` / `… must be a text value.` (as plan 1's coercion, with the label lower-cased) |
| login failure | `email`: `These credentials do not match our records.` |
| login throttle | `email`: `Too many login attempts. Please try again in {seconds} seconds.` |

**Login throttle.** 5 failed attempts per minute, keyed by lower-cased email plus IP. A success clears the count.
