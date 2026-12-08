# Fields

Every field a resource shows or edits is declared in its `Fields`. Nothing else is readable or writable through the
panel. Each constructor names the component the list, detail page and form use. Settings chain onto it:

```go
panel.Text("License plate", "license_plate").Required().Max(12).Unique().Searchable()
```

## Constructors

| Constructor | Component | Notes |
| --- | --- | --- |
| `panel.Text(label, attribute)` | text | `Max` limits the length. |
| `panel.Number(label, attribute)` | number | `Min` and `Max` limit the value. |
| `panel.Decimal(label, attribute)` | decimal | Bind it to a `numeric.Decimal` column. Values travel as strings, such as `"4.92"`, so no precision is lost. |
| `panel.Select(label, attribute, options)` | select | `options` returns `[]panel.Option{Value, Label, Group}` and runs for each request, so it can depend on the user. Use it for fixed lists; for another resource's records, use `BelongsTo`. |
| `panel.Date(label, attribute)` | date | A calendar day, sent and received as `YYYY-MM-DD`. Bind it to a `date.Date` column. |
| `panel.DateTime(label, attribute)` | datetime | Read-only. Values are UTC timestamps. |
| `panel.Color(label, attribute)` | color | A `#rrggbb` hex color, stored lowercase. |
| `panel.URL(label, attribute)` | url | An absolute `http` or `https` address, shown as a link that opens in a new tab. |
| `panel.Badge(label, attribute)` | badge | Display-only. `.Map(...)` picks each value's style. |
| `panel.Markdown(label, attribute)` | markdown | The form edits the source; the detail page renders it when a renderer is installed. Hidden on the list. See [Markdown](markdown.md). |
| `panel.BelongsTo(label, attribute, resourceKey)` | belongs_to | The column holds another resource's id. See [Relationships](resources.md#relationships). |
| `panel.HasMany(label, name, resourceKey, foreignKey)` | has_many | A card listing the other resource's records whose `foreignKey` holds this record's id. Detail page only. Needs a `BelongsTo` pointing back. |
| `panel.MorphTo(label, name, panel.MorphType(value, resourceKey)...)` | morph_to | Reads `<name>_type` and `<name>_id`. Lists and detail pages only. |
| `panel.MorphMany(label, name, resourceKey, morphName)` | morph_many | Like `HasMany`, for the other side of a `MorphTo`. No "Create" button. |
| `panel.Checklist[M](label, name, options, load, save)` | checklist | Checkboxes stored outside the record's columns, such as a user's roles. See [Permissions](permissions.md). |
| `panel.Tags[M](label, name, suggest, load, save)` | tags | Names stored outside the record, trimmed and deduplicated: at most 20, each up to 50 characters. Hidden on the list. Use `tags.Field` instead. |
| `panel.Image[M]`, `panel.Images[M]`, `panel.File[M]` `(label, name, hooks)` | image, images, file | Uploads stored outside the record. Use the `media` constructors instead. |

The integrations supply ready-made fields:

| Constructor | Guide |
| --- | --- |
| `tags.Field[M](label, name, tagType)` | [Tags](tags.md) |
| `media.Image[M](label, name)`, `media.Images[M]`, `media.File[M]` | [Media](media.md) |
| `translatable.Text[M](label, attribute)`, `translatable.Markdown[M]` | [Translatable fields](translatable.md) |
| `activity.Field()` | [Activity log](activity.md) |

Two wrappers turn a field into a read-only value worked out by code. Both hide it from forms:

- `panel.Computed[M](field, func(record M) any)` reads from the record.
- `panel.ComputedContext[M](field, func(ctx, record M) (any, error))` may query. It runs once per record shown, so
  hide it from the list when it queries.

## Settings

| Setting | Applies to | Effect |
| --- | --- | --- |
| `.Required()` | editable fields | The form needs a value. |
| `.Min(n)`, `.Max(n)` | `Number`; `Max` also on `Text`, `URL`, translatable | Value bounds. On text, `Max` is the length. |
| `.Places(n)`, `.MinDecimal(s)`, `.MaxDecimal(s)` | `Decimal` | Most digits after the point, and bounds as strings. |
| `.Suffix("mi")` | displayed values | A unit shown after the value. |
| `.Grouped()` | `Number` | Thousands separators: `8,250`. |
| `.Map(map[string]string{...})` | `Badge` | Value to style: `success`, `info`, `warning`, `danger`, `neutral` (default). |
| `.LinkText(text)` | `URL` | Shows `text` instead of the address. |
| `.Unique()` | column fields | Create and edit refuse a value another record has, with a `422`. |
| `.Searchable()` | column fields, not translatable | The list's search box matches it. |
| `.Sortable(false)` | column fields | Turns off sorting by this column. Column fields sort by default; translatable fields never do. See [Sorting](resources.md#sorting). |
| `.Filterable()` | `Select`, `Badge`, `BelongsTo`, `Date`, `DateTime` | Adds a list filter with no query code. See [Filters](resources.md#filters). |
| `.HideFromIndex()`, `.HideFromDetail()`, `.HideFromForm()` | any | Hides it on that page. A hidden form field can't be written. |
| `.Parent()` | `BelongsTo`, one per resource | Breadcrumbs follow it. See [Breadcrumbs](resources.md#breadcrumbs). |
| `.Collapsed()` | `HasMany`, `MorphMany` | The card starts collapsed and loads when opened. |
| `.Tab(name)` | `HasMany`, `MorphMany` | Cards with the same tab name share one card with tabs. |
| `.Accept(mimeTypes...)`, `.MaxSize(bytes)`, `.MaxFiles(n)` | media fields | Upload limits. Defaults: 10 MB a file, 10 files on `Images`. |
| `.Locales(locales...)` | translatable fields | The languages the form edits. |
| `.Rule(func(value any) string)` | editable fields | An extra check. Return a message, or `""` to pass. See [Your own rules](resources.md#your-own-rules). |
| `.Messages(map[string]string{...})` | editable fields | Replaces messages by rule. See [Custom messages](resources.md#custom-messages). |

`Filterable`, `Parent`, `Collapsed` and `Tab` on the wrong kind of field, and `Searchable` on a translatable one,
stop the app at boot with a message naming the field. Action forms use `Text`, `Number`, `Select`, `Date` and media fields; see
[Actions](resources.md#actions).
