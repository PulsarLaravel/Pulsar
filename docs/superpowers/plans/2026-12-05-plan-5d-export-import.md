# Export and Import Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** CSV and XLSX export of a resource's visible records and all-or-nothing import of new and changed records, in
the contract, the UI and both cores, with optional Simple Excel integrations and the fleet demo using them.

**Architecture:** The core owns the routes, scope and policies, the columns, cell conversion, CSV formula escaping and
validation; it reads and writes files only through a `Spreadsheets` hook (write rows to a sink, read rows from bytes).
The integration implements the hook with each language's Simple Excel port.

**Tech Stack:** pulsar-ui (React, vitest), Go (`github.com/spatie/simple-excel-go` v0.1.1), Rust
(`spatie-simple-excel` 1.0.2).

**Spec:** `docs/superpowers/specs/2026-12-05-plan-5d-export-import-design.md`

## Global Constraints

- A panel without the integration behaves exactly as before, except that index props carry `export_url: null` and
  `import_url: null`.
- Go and Rust payloads identical; the shared fixture `conformance/fixtures/cars-export.json` pins the exported rows.
- Messages exactly as the spec lists them; errors under the key `import` as a list, at most 20 plus `…and {n} more.`
- Limits: 5 MiB, 1,000 data rows. Export filename `{key}.{format}`.
- No code comments; `panel` name in code; guard clauses; no single-letter names.

## Review Focus

1. **Scope and view.** A coordinator's export holds only Acme's cars; a record the `view` policy refuses is left out.
   Tasks 2 and 5.
2. **Import writes nothing it shouldn't.** A row updating an out-of-scope id, or a create a policy refuses, fails the
   import and saves nothing. Tasks 3 and 6.
3. **All or nothing.** Ten valid rows and one invalid row save nothing; the error names the row. Tasks 3 and 6.
4. **Formula escaping.** A text value `=1+1` exports as `'=1+1` in CSV and imports back as `=1+1`. Tasks 2–3, 5–6.
5. **Round trip.** An exported CSV and XLSX of the seeded cars imports back with no changes and no errors. Tasks 4 and 7.

---

### Task 1: Contract and UI

**Files:** `docs/protocol/resource-index.schema.json`, `docs/protocol/README.md`, `pulsar-ui/src/protocol.ts`
(regenerated), `pulsar-ui/src/components/ExportMenu.tsx`, `ImportDialog.tsx` + tests, the index page.

- Index props gain required `export_url` and `import_url` (string or null).
- Export menu: shown when `export_url` is set; items "CSV" and "Excel" link to `{export_url}/csv` and `/xlsx` with the
  page's current `search` and `filter_*` query.
- Import button: shown when `import_url` is set; a dialog with a file input (`.csv,.xlsx`) posts it with Inertia as
  multipart; `errors.import` (list) shows as a list in the dialog.
- Tests: menu hidden/shown and URLs carry the query; dialog posts `file` and shows the error list.
- Commit `feat(pulsar-ui): export and import`.

### Task 2: Go core export

**Interfaces — Produces:**
`panel.Spreadsheets{Write func(ctx, format string, sink io.Writer, headers []string, rows iter.Seq2[[]any, error]) error; Read func(ctx, format string, content []byte) ([]string, [][]any, error)}`;
`Options.Spreadsheets *panel.Spreadsheets`. Formats are `"csv"` and `"xlsx"`. Written cells are `nil`, `int64` or
`string`; read cells are `nil`, `int64`, `float64`, `string` or `time.Time`.

- Route `GET {path}/resources/{key}/export/{format}`; index props `export_url`, `import_url` (import part returns null
  until Task 3).
- Tests `pulsar-go-demo/tests/feature/panel_export_core_test.go` with an in-memory `Spreadsheets` that records headers
  and rows: columns and order, values per component, search and filters honoured, coordinator scope, view-refused
  records left out, CSV escaping, 404 without the integration or for an unknown format, `export_url` null without it.
- Commit `feat(pulsar-go): export`.

### Task 3: Go core import

- Route `POST {path}/resources/{key}/import`; `import_url` set when the integration is installed and `create` allows.
- Cell conversion and row processing per the spec, in one transaction, reusing the form's validation and policies.
- Tests `panel_import_core_test.go`: create and update rows, partial update, unknown column, ignored non-editable
  column, every file-level message, row messages with row numbers, out-of-scope id, policy refusal, all-or-nothing,
  the 20-problem cap, CSV unescaping, empty rows skipped, toast text, activity logged per record.
- Commit `feat(pulsar-go): import`.

### Task 4: Go integration and demo

**Produces:** `spreadsheet.New() *panel.Spreadsheets` in `panel.local/panel/spreadsheet`.

- CSV and XLSX through simple-excel-go; XLSX dates read as `time.Time`.
- Demo installs it; tests `tests/feature/panel_spreadsheet_test.go`: CSV and XLSX export of cars, round trip for both
  formats, XLSX import of a new car, the shared fixture comparison.
- Fixture `conformance/fixtures/cars-export.json` (rows of the admin's CSV export of seeded cars, as read back).
- Commit `feat(pulsar-go): optional spreadsheet integration`.

### Task 5: Rust core export

**Produces:** `panel::Cell` (`Empty`, `Integer(i64)`, `Number(f64)`, `Text(String)`, `Date(String)`),
`panel::Spreadsheets::new(write, read)`; builder `.spreadsheets(spreadsheets)`.

- Same behaviour as Task 2. Tests `pulsar-rust-demo/tests/panel_export_core.rs`.
- Commit `feat(pulsar-rust): export`.

### Task 6: Rust core import

- Same behaviour as Task 3. Tests `pulsar-rust-demo/tests/panel_import_core.rs`.
- Commit `feat(pulsar-rust): import`.

### Task 7: Rust integration and demo

**Produces:** feature `spatie-simple-excel`: `panel::spreadsheet::simple_excel() -> Spreadsheets`.

- Mirrors Task 4, including the shared fixture comparison. Commit `feat(pulsar-rust): optional spreadsheet integration`.

### Task 8: Conformance and docs

- Scenarios: cars index (admin) and cars index (viewer, `import_url` null), unknown export format (404).
- Docs `spreadsheets.md` in both packages, installation options, index docs, skills updated and copied into the demos.
- Commit `test(conformance): export and import`.
