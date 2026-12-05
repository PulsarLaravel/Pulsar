# Plan 9: Translatable fields

The main spec's last open item: "Translatable — backs a Translatable wrapper for any text field", from Spatie's
ports (Go `github.com/spatie/laravel-translatable-go` v0.1.1, Rust `spatie-laravel-translatable` 0.1.4). Plan 5c
deferred it until a demo field needed one. The demo now has a real one: **pickup instructions** on a location, which
executives flying in from abroad read in their own language.

## Decisions

- 2026-12-05: the user said "keep going"; the calls below are mine, in the same dive-in mode as plans 5–8.

## The field (panel core, both languages)

- A wrapper around a **text** or **markdown** field whose column holds a JSON object of locale → text
  (`{"en": "...", "fr": "..."}`), the Spatie ports' storage format.
- Locales are given on the field, the first being the default: `.Locales("en", "fr")` / `.locales(["en", "fr"])`.
  A translatable field without locales fails boot (`panel: translatable field %q on %q has no locales`).
- **Values:** the list shows the text in the current locale, with the integration's fallback (Spatie's
  `GetTranslation` with fallback), or null. The detail page and form get the whole map, one key per configured locale
  (a missing translation is `""`). Markdown renders per locale on the detail page.
- **Input:** an object of locale → string.
  - not an object, or a non-string value: `The :attribute field must be a set of translations.`
  - a key outside the locales: `The :attribute field has no :locale translation.`
  - each translation runs the inner field's rules; its messages name the locale: `The pickup instructions (fr) field
    must not be longer than 500 characters.`
  - `Required` means the default locale's translation: `The :attribute field is required.`
  - Empty translations are dropped before saving; all messages go under the field's attribute.
- **Descriptor:** `locales` (array of strings), present only on translatable fields.
- **Tools:** `{type: "object", properties: {<locale>: <inner schema>}, additionalProperties: false}`.
- **Not supported:** `Searchable` (boot fails) and filters.
- **Export and import:** exports write the translations as a JSON object; imports read the same JSON through the same
  rules; a blank cell (or `null`) leaves the translations as they are, as for any other field.

## Integration

- Optional, like tags and media: Go package `panel.local/panel/translatable` (`translatable.Text[M](label, attribute)`,
  `translatable.Markdown[M](...)`), Rust feature `spatie-translatable` (`panel::translatable::text(label, column)`,
  `panel::translatable::markdown(...)`). The integration supplies the list display through the Spatie port, using its
  configured locale and fallback locale.

## UI

- `locales` on a descriptor wraps the inner component: the form shows one input per locale labelled
  `Pickup instructions (EN)`, the detail page shows each non-empty translation under its locale code, the list shows
  the string.

## Demo

- Location gains `pickup_instructions` (JSON, default `{}`), a translatable Markdown field "Pickup instructions"
  in English and French, max 500, hidden on the list. Both demos migrate. The seed gives location 1 both languages.

## Proof

- Core tests in both languages through the demo: the map on detail and form, the list fallback, each validation
  message, required, unknown locale, empty translations dropped, tool schema, boot errors.
- UI tests: per-locale inputs and submission, detail rendering.
- Conformance: location detail and form captures carry the map; a scenario saving translations and one refused.
