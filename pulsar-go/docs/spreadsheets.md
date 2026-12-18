# Export and import

Every resource's list page can download its records as CSV or Excel and take a CSV or Excel file back to create and
update records in one go. The `panel.local/panel/spreadsheet` package reads and writes the files with
[Simple Excel](https://github.com/spatie/simple-excel-go). It's optional: without it, the list page has no Export or
Import button and the routes answer `404`.

## Install

```go
import "panel.local/panel/spreadsheet"

func Integrate(options *panel.Options) {
	options.Spreadsheets = spreadsheet.New()
}
```

To use another library, set `Options.Spreadsheets` to your own `&panel.Spreadsheets{Write, Read}`. `Write` gets the
format (`csv` or `xlsx`), the headers and the rows; cells are `nil`, `int64` or `string`. `Read` returns the first row
as headers and the rest as rows; cells may be `nil`, `int64`, `float64`, `string`, `bool` or `time.Time`.

## Export

The Export menu downloads `{key}.csv` or `{key}.xlsx` from `GET {path}/resources/{key}/export/{format}`. It holds
every record the list would show for the current search and filters, across all pages, in the list's current order.
The resource's `Scope` applies, and a record whose `View` policy refuses is left out.

The header row is `id` and then the attribute of each column field shown on the detail page, in field order. Cells hold
stored values, not what the page displays: a select's value, a belongs-to's id, a date as `2026-12-05`, a date-time as
`2026-12-05T10:00:00Z`. Computed, tags, checklist, media, has-many, morph-many and morph-to fields aren't exported.

In CSV, text that starts with `=`, `+`, `-`, `@`, `'`, a tab or a carriage return gets a leading `'`, so a spreadsheet
application doesn't run it as a formula. Import removes it again.

## Import

The Import button takes a CSV or Excel file, at most 5 MiB and 1,000 rows. The type comes from the file's bytes, not
its name. It needs the resource's `Create` policy to show; each row is then checked like a form save. The button posts
the file as `file` to `POST {path}/resources/{key}/import`.

- A row with an `id` updates that record: it must be in the user's `Scope` and pass `Update`, and only the columns in
  the file change.
- A row without an `id` creates a record: it must pass `Create`, gets `Defaults`, and must fill every required field.
- Columns are field attributes. `id` and editable column fields are read; other fields' columns, such as `status` or
  `updated_at` in an export, are ignored; anything else is an error. A row with only empty cells is skipped.
- A number or belongs-to cell may hold `12`, `12.0` or an Excel number. An Excel date in a date field becomes
  `2026-12-05`.

Every row goes through the same validation, events and activity log as the form, all in one transaction. If any row
fails, nothing is saved and the list page shows each problem on its own line, such as `Row 3: The vin field is required.` (the header
is row 1), up to 20. Otherwise the list page shows `Imported 3 cars.`
