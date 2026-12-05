# Translatable fields

The `panel.local/panel/translatable` package makes a text or Markdown field translatable, backed by
[laravel-translatable](https://github.com/spatie/laravel-translatable-go). It's optional: a panel without it works as
before.

## Install

Register laravel-translatable with your packages. `FallbackAny` lets the list show any translation when the current
locale's is missing.

```go
import spatietranslatable "github.com/spatie/laravel-translatable-go"

spatietranslatable.New(func(config *spatietranslatable.Config) { config.FallbackAny = true }),
```

## The model

Store translations in a JSON column (`table.JSON("pickup_instructions").Default("{}")`) and implement
`translatable.Model` from the Spatie package on the model, so it can read and write the column:

```go
type Location struct {
	PickupInstructions db.JSON[map[string]string] `json:"pickup_instructions" db:",default"`
}

func (*Location) TranslatableAttributes() []string { return []string{"pickup_instructions"} }
func (location *Location) TranslationAttribute(column string) (any, error)      { /* return the map as map[string]any */ }
func (location *Location) SetTranslationAttribute(column string, value any) error { /* store it back */ }
```

## A translatable field

```go
import "panel.local/panel/translatable"

translatable.Markdown[models.Location]("Pickup instructions", "pickup_instructions").Locales("en", "fr").Max(500),
translatable.Text[models.Location]("Tagline", "tagline").Locales("en", "fr").Required(),
```

- `Locales` lists the languages, the default first. A translatable field without locales fails at boot.
- The list shows the text in the current locale, with laravel-translatable's fallback. The detail page and the form
  get every language: the form has one input per language, labelled `Pickup instructions (FR)`.
- A value is an object of language to text. Empty translations are dropped before saving. Other rules (`Max`, and
  Markdown rendering) apply to each language; their messages name it: `The pickup instructions (fr) field must not
  be longer than 500 characters.` `Required` means the default language.
- Refused values: anything but an object of strings (`The :attribute field must be a set of translations.`), and a
  language that isn't listed (`The :attribute field has no :locale translation.`).
- Not supported: `Searchable` (boot fails) and filters.
- Exports write the translations as a JSON object; imports read the same JSON back through the same rules, and a
  blank cell leaves the translations as they are.
- Tools describe it as an object with one string property per language.
