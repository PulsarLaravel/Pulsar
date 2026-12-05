# Plan 5c-1: Markdown and Tags fields

Part of plan 5 (5a permissions, 5b activity log, **5c rich fields**, 5d export and import). 5c splits in two:
**5c-1 Markdown and Tags** (this document) and 5c-2 media (Image, Images, File), which needs uploads, storage and
conversions and gets its own design. Translatable waits until a demo field needs it.

## Intent

Admins write long-form notes and attach short labels to records. Nova has a Markdown field and a Tags field; the main
spec names Spatie's Markdown and Tags ports as the packages behind them, in both languages. A panel without either
integration must behave exactly as before.

## Goals

- **Markdown field.** `panel.Markdown(label, attribute)` / `Field::markdown(label, column)`. A column holds the source.
  The form edits the source in a textarea. The detail page shows rendered HTML when a renderer is installed, and the
  plain source (whitespace kept) when none is. Hidden on the index.
- **Markdown integration.** Optional. Go package `panel.local/panel/markdown` (`markdown.Install(options)`), Rust
  feature `spatie-markdown` (`.markdown()`), both rendering with Spatie's port and its safe defaults: raw HTML and
  unsafe links never reach the page.
- **Tags field.** A virtual field like Checklist: it loads and saves through hooks, inside the record's transaction.
  Its value is a list of names. The form is a tag input: type, press Enter or comma, remove with ×, with the known
  tags of its type offered as suggestions. Detail shows chips. Hidden on the index.
- **Tags integration.** Optional. Go package `panel.local/panel/tags`, Rust feature `spatie-tags`. A field
  (`tags.Field[M](label, attribute, type)` / `panel::tags::field::<R>(label, attribute, type)`) stores names with
  Spatie's tags under a tag type, and a filter (`tags.Filter` / `panel::tags::filter`) narrows a list to records with
  one tag.
- **Demo.** Cars gain Features (tags, type `features`) and Notes (markdown); Drivers gain Languages (tags, type
  `languages`). The shared seed carries them. Both demos install both integrations.
- **Contract.** Components `markdown` and `tags`; a descriptor flag `rendered` on markdown fields.

## Non-goals

- A live preview or toolbar in the Markdown editor.
- Tags on the index, tag colours, ordering tags in the UI, managing the tag vocabulary as a resource.
- Translated tags. Names are stored and read in the package's default locale.
- Logging tag changes in the activity log (they don't change a model column).

## Anti-goals

- Rendering a script, an inline event handler or a `javascript:` link from a record's notes.
- Tags that bypass validation: an empty name, a 300-character name, or 500 tags on one record.

## Constraints

- Go and Rust payloads are identical, with one documented exception: the markup of rendered Markdown comes from each
  language's renderer (goldmark in Go, pulldown-cmark in Rust) and can differ in attributes (Rust adds
  `rel="noopener noreferrer"` to links) and in how dropped raw HTML shows. The contract says so. The conformance seed
  uses Markdown both render byte-identically.
- Tag validation, in both languages: each name trimmed; empty names dropped; duplicates dropped keeping the first;
  a name longer than 50 characters fails with `Each tag may not be longer than 50 characters.`; more than 20 tags fails
  with `There may not be more than 20 tags.`
- A tag field's suggestions are the tags of its type. Tag types are a shared vocabulary across teams; the docs say so.
- Code uses the neutral `panel` name, no comments, guard clauses, no single-letter names (Go's `t` and `fake` aside).

## Approaches

1. **Server renders with the Spatie port, contract tolerates markup differences** (picked). Uses the packages the main
   spec names, keeps sanitising on the server, and confines the only cross-language difference to one documented
   string.
2. Send the source only and render in the browser. Payloads stay identical, but it drops the Spatie port the main
   spec names and moves sanitising into the client.
3. Force identical HTML by post-processing both renderers. Fragile: every renderer update can break it.

For tags, a dedicated virtual field (like Checklist) beats a relation field: tags are free-form names, not records the
admin picks from a resource.

## What's left to the builder

Component styling, the exact tag-input interactions beyond Enter, comma and ×, and how each core stores the renderer
hook.
