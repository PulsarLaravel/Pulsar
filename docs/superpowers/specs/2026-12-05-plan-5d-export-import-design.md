# Plan 5d: Export and import

Last part of plan 5 (5a permissions, 5b activity log, 5c rich fields, **5d export and import**). The main spec says
Simple Excel backs "built-in Export and Import actions (CSV/XLSX) on every resource". The ports are Go
`github.com/spatie/simple-excel-go` v0.1.1 and Rust `spatie-simple-excel` 1.0.2.

## Decisions

- 2026-12-05: the user said "keep going"; the calls below are mine, made in the same dive-in mode as 5a–5c.

## Intent

An admin downloads the records they're looking at as a spreadsheet, edits or extends it, and uploads it to change the
records in one go. Typical uses in the fleet demo: export the cars to check mileage in Excel; import a list of new cars
from a supplier's sheet.

## Goals

- **Export.** Every resource's index page has an Export menu with CSV and Excel. It downloads every record the index
  would show for the current search and filters, across all pages, in index order, through the resource's Scope.
  A record whose `view` policy refuses is left out, because the export carries detail-page columns.
- **Import.** Every resource whose `create` policy allows has an Import button. The admin uploads a CSV or XLSX file.
  Each row with an `id` updates that record; each row without one creates a record. All rows are saved in one
  transaction, or none are.
- **Round trip.** An exported file imports back unchanged. Headers are field attributes (`license_plate`), not labels,
  and values are stored values (a select's value, a belongs-to's id), not display text.
- **Optional integration.** Like tags and media. Go package `panel.local/panel/spreadsheet`, Rust feature
  `spatie-simple-excel`. The core owns the routes, scope, policies, columns, value conversion and validation; the
  integration only reads and writes files. Without it there's no Export menu or Import button, and the routes answer
  404.

## Non-goals

- Lenses, relation panels and dashboards don't export.
- No column chooser, no background jobs, no emailed exports, no import preview.
- List fields (checklist, tags), media fields, has-many, morph-many and morph-to don't export or import. Morph-to is a
  pair of columns that needs its own design.
- ODS isn't offered, though both ports support it.

## Anti-goals

- An export must never contain a record or a column the admin couldn't see in the panel.
- An import must never write what the admin couldn't write through the form: every row goes through the same
  validation, defaults, policies, events and activity log as a form save.
- A partly applied import.

## Columns

- **Export:** `id`, then every column field visible on the detail page, in field order. That excludes computed
  fields, list fields, media fields and relations other than belongs-to.
- **Import:** a header is an editable column field's attribute, or `id`. Headers of known but non-editable columns,
  such as `updated_at`, are ignored, so an exported file imports back. Any other header is an error. Header cells are
  trimmed.

## Values

Export writes each field's stored value:

| Component | Cell |
|---|---|
| number, belongs_to | integer |
| text, markdown, color, select, badge | text |
| decimal | text, such as `12.50` |
| date | text, `YYYY-MM-DD` |
| datetime | text, ISO 8601 UTC, such as `2026-12-05T10:00:00Z` |

A null value is an empty cell. In CSV, a text value beginning with `=`, `+`, `-`, `@`, a tab or a carriage return is
written with a leading `'`, so spreadsheet applications don't run it as a formula. Import removes that `'` again.
XLSX cells are typed, so they need no escaping.

Import converts each cell to the JSON the form would send, then validates it like a form save:

- An empty cell is null.
- number and belongs_to: an integer if the cell holds one (`12`, `12.0` or the XLSX number 12); otherwise the text,
  which fails validation with the field's type message.
- date: an XLSX date becomes `YYYY-MM-DD`; text stays as it is.
- Everything else: text. An XLSX number becomes its shortest decimal text.
- `id`: a positive integer, or empty for a new record.

A row that only has empty cells is skipped.

## Import rules

- Multipart field `file`. The type comes from the bytes: XLSX is recognised as a spreadsheet archive; anything else must
  be valid UTF-8 text and is read as CSV. At most 5 MiB and 1,000 data rows.
- The whole import runs in one transaction. Each row goes through the same path as the form: an update finds the
  record through Scope, checks `update`, and validates only the columns present; a create checks `create`, applies
  `defaults`, and validates every field. Events and the activity log fire per record, as for a form save.
- If any row fails, nothing is saved and the panel goes back to the index with every problem listed, up to 20.
  Otherwise it goes to the index with a toast.

Messages (Laravel's wording where Laravel has one):

- `The file field is required.`
- `The file field must be a file of type: csv, xlsx.`
- `The file field must not be greater than 5120 kilobytes.`
- `The file could not be read.`
- `The file has no rows.`
- `The file may not have more than 1000 rows.`
- `The file has an unknown column "{header}".`
- `Row {n}: {message}`, where `n` is the spreadsheet row (the header is row 1) and `message` is the field's usual
  validation message.
- `Row {n}: This action is unauthorized.` when a policy refuses.
- `Row {n}: The selected id is invalid.` when the id isn't a record in scope.
- When more than 20 problems are found: `…and {n} more.` as the last line.
- Toast: `Imported 1 car.` or `Imported 3 cars.`, using the resource's singular and plural names, lowercased.

The errors go under the key `import` as one message with one problem per line, so the index page shows them together.
(Inertia shares only the first message per key, so a list would reach the page as its first problem.)

## Routes and contract

- `GET {panel}/resources/{key}/export/{format}` with `format` `csv` or `xlsx`, and the index's own `search` and
  `filter_*` query parameters. It answers with an attachment named `{key}.{format}`. It needs `view_any`. An unknown
  format is a 404.
- `POST {panel}/resources/{key}/import`.
- The index props gain `export_url` (`{panel}/resources/{key}/export`, or null without the integration) and
  `import_url` (null without the integration or when `create` refuses). The UI adds the format and the current query to
  `export_url`.

## Demo and proof

- The fleet demo installs the integration. Nothing else in the demo changes.
- Each language's demo tests cover CSV and XLSX export, the round trip, a create and an update import, every message
  above, scope and policy refusals, and the all-or-nothing rule.
- Parity: both languages read their own CSV export of the seeded cars back with their own reader, and compare the rows
  to one shared fixture, `conformance/fixtures/cars-export.json`. Conformance gains index scenarios showing
  `export_url` and `import_url`, and a 404 for an unknown export format.

## Left to the builder

- How each core streams the export: in pages of records, through the integration's writer.
- Whether the import's per-row work reuses the form's store and update code or a shared helper, as long as the
  behaviour above holds.
