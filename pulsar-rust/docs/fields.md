# Fields

Every field a resource shows or edits is returned from its `fields`. Nothing else is readable or writable through the
panel. Each constructor names the component the list, detail page and form use, and binds a typed model column, so a
column of the wrong type doesn't compile. Settings chain onto it:

```rust
Field::text("License plate", Car::license_plate).required().max(12).unique().searchable()
```

## Constructors

| Constructor | Component | Notes |
| --- | --- | --- |
| `Field::text(label, column)` | text | `max` limits the length. |
| `Field::number(label, column)` | number | An `i64` column. `min` and `max` limit the value. |
| `Field::decimal(label, column)` | decimal | A `numeric::Decimal` column. Values travel as strings, such as `"4.92"`, so no precision is lost. |
| `Field::select(label, column, lookup)` | select | `lookup` is an async function returning `SelectOption::new(value, label)` (optionally `.group(name)`), so it can depend on the user. Use it for fixed lists; for another resource's records, use `belongs_to`. |
| `Field::date(label, column)` | date | A `civil::Date` column, sent and received as `YYYY-MM-DD`. |
| `Field::datetime(label, column)` | datetime | Read-only. A `Timestamp` or `Option<Timestamp>` column; values are UTC timestamps. |
| `Field::color(label, column)` | color | A `#rrggbb` hex color, stored lowercase. |
| `Field::url(label, column)` | url | An absolute `http` or `https` address, shown as a link that opens in a new tab. |
| `Field::badge(label, column)` | badge | Display-only. `.map(...)` picks each value's style. |
| `Field::markdown(label, column)` | markdown | The form edits the source; the detail page renders it when a renderer is installed. Hidden on the list. See [Markdown](markdown.md). |
| `Field::belongs_to::<R>(label, column)` | belongs_to | The column holds the id of a record of resource `R`. See [Relationships](resources.md#relationships). |
| `Field::has_many::<R>(label, back)` | has_many | A card listing `R`'s records whose `back` column holds this record's id. Detail page only. |
| `Field::morph_to(label, type_column, id_column).type_of::<R>(value)` | morph_to | One type and id column pair pointing at several resources. Lists and detail pages only. |
| `Field::morph_many::<R>(label, name)` | morph_many | Like `has_many`, for the other side of a `morph_to`. No "Create" button. |
| `Field::checklist(label, name, options, load, save)` | checklist | Checkboxes stored outside the record's columns, such as a user's roles. See [Permissions](permissions.md). |
| `Field::tags(label, name, suggest, load, save)` | tags | Names stored outside the record, trimmed and deduplicated: at most 20, each up to 50 characters. Hidden on the list. Use `panel::tags::field` instead. |
| `Field::image`, `Field::images`, `Field::file` `(label, name, hooks)` | image, images, file | Uploads stored outside the record. Use the `panel::media` constructors instead. |

The integrations supply ready-made fields, each behind its cargo feature:

| Constructor | Guide |
| --- | --- |
| `panel::tags::field::<R>(label, name, tag_type)` | [Tags](tags.md) |
| `panel::media::image(label, name)`, `images`, `file` | [Media](media.md) |
| `panel::translatable::text(label, column)`, `markdown` | [Translatable fields](translatable.md) |
| `panel::activity::field::<C, M>()` | [Activity log](activity.md) |

Two settings turn a field into a read-only value worked out by code. Both hide it from forms:

- `.computed(|record| ...)` reads from the record.
- `.computed_with(|user, record| async move { ... })` may query. It runs once per record shown, so hide it from the
  list when it queries.

Action forms have no model column, so they use `Field::text_input`, `number_input`, `date_input`, `select_input`,
`url_input` and `badge_input`, each `(label, name)`, plus media fields. See [Actions](resources.md#actions).

## Settings

| Setting | Applies to | Effect |
| --- | --- | --- |
| `.required()` | editable fields | The form needs a value. |
| `.min(n)`, `.max(n)` | `number`; `max` also on `text`, `url`, translatable | Value bounds. On text, `max` is the length. |
| `.places(n)`, `.min_decimal(s)`, `.max_decimal(s)` | `decimal` | Most digits after the point, and bounds as strings. |
| `.suffix("mi")` | displayed values | A unit shown after the value. |
| `.grouped()` | `number` | Thousands separators: `8,250`. |
| `.map([("out", "info"), ...])` | `badge` | Value to style: `success`, `info`, `warning`, `danger`, `neutral` (default). |
| `.link_text(text)` | `url` | Shows `text` instead of the address. |
| `.unique()` | column fields | Create and edit refuse a value another record has, with a `422`. |
| `.searchable()` | column fields, not translatable | The list's search box matches it. |
| `.sortable(false)` | column fields | Turns off sorting by this column. Column fields sort by default; translatable fields never do. See [Sorting](resources.md#sorting). |
| `.filterable()` | `select`, `badge`, `belongs_to`, `date`, `datetime` | Adds a list filter with no query code. See [Filters](resources.md#filters). |
| `.hide_from_index()`, `.hide_from_detail()`, `.hide_from_form()` | any | Hides it on that page. A hidden form field can't be written. |
| `.parent()` | `belongs_to`, one per resource | Breadcrumbs follow it. See [Breadcrumbs](resources.md#breadcrumbs). |
| `.collapsed()` | `has_many`, `morph_many` | The card starts collapsed and loads when opened. |
| `.tab(name)` | `has_many`, `morph_many` | Cards with the same tab name share one card with tabs. |
| `.accept([...])`, `.max_size(bytes)`, `.max_files(n)` | media fields | Upload limits. Defaults: 10 MB a file, 10 files on `images`. |
| `.locales([...])` | translatable fields | The languages the form edits. |
| `.rule(\|value\| ...)` | editable fields | An extra check. Return `Some(message)` to refuse, `None` to pass. See [Your own rules](resources.md#your-own-rules). |
| `.messages([("unique", "..."), ...])` | editable fields | Replaces messages by rule. See [Custom messages](resources.md#custom-messages). |

`parent`, `collapsed` and `tab` on the wrong kind of field panic when the field is built. `filterable` on the wrong
kind, `searchable` on a translatable field, and two parents or a parent loop stop the app at boot. Each message names
the field.
