# Translatable fields

The `spatie-translatable` feature makes a text or Markdown field translatable, backed by
[laravel-translatable](https://spatie.be/docs/laravel-translatable-rust/v1/introduction). It's optional: a panel
without it works as before.

## Install

```toml
panel = { version = "...", features = ["spatie-translatable"] }
spatie-laravel-translatable = "0.1.4"
```

Register its provider, and let the list show any translation when the current locale's is missing:

```rust
providers.add(spatie_translatable::service_provider());
// in with_config:
config.section_mut::<spatie_translatable::Translatable>().fallback_any = true;
```

## The model

Store translations in a JSON column (`table.json("pickup_instructions").default("{}")`):

```rust
#[default]
pub pickup_instructions: Json<serde_json::Value>,
```

## A translatable field

```rust
panel::translatable::markdown("Pickup instructions", Location::pickup_instructions)
    .locales(["en", "fr"])
    .max(500),
panel::translatable::text("Tagline", Location::tagline).locales(["en", "fr"]).required(),
```

- `.locales` lists the languages, the default first. A translatable field without locales fails at boot.
- The list shows the text in the current locale, with laravel-translatable's fallback. The detail page and the form
  get every language: the form has one input per language, labelled `Pickup instructions (FR)`.
- A value is an object of language to text. Empty translations are dropped before saving. Other rules (`.max`, and
  Markdown rendering) apply to each language; their messages name it: `The pickup instructions (fr) field must not
  be longer than 500 characters.` `.required()` means the default language.
- Refused values: anything but an object of strings (`The :attribute field must be a set of translations.`), and a
  language that isn't listed (`The :attribute field has no :locale translation.`).
- Not supported: `.searchable()` (boot fails) and filters.
- Exports write the translations as a JSON object; imports read the same JSON back through the same rules, and a
  blank cell leaves the translations as they are.
- Tools describe it as an object with one string property per language.
