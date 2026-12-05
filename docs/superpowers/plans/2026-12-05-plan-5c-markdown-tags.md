# Markdown and Tags Fields Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Markdown and Tags fields in the contract, the UI and both cores, with optional Spatie-backed integrations and
the fleet demo using them.

**Architecture:** Two new components. Markdown is a column field whose detail value is rendered by an optional hook;
Tags is a virtual field with load/save hooks like Checklist. Each Spatie port is wired by an optional integration.

**Tech Stack:** pulsar-ui (React, vitest), Go (`github.com/spatie/laravel-markdown-go` v0.1.3,
`github.com/spatie/laravel-tags-go` v0.1.2), Rust (`spatie-laravel-markdown` 0.1.2, `spatie-laravel-tags` 0.1.2).

**Spec:** `docs/superpowers/specs/2026-12-05-plan-5c-markdown-tags-design.md`

## Global Constraints

- A panel without either integration behaves exactly as before; existing suites stay green.
- Go and Rust payloads identical, except rendered Markdown markup (documented).
- Tag messages: `Each tag may not be longer than 50 characters.`, `There may not be more than 20 tags.`
- No code comments; `panel` name in code; guard clauses; no single-letter names.

## Review Focus

1. **Script in notes.** Source `<script>alert(1)</script>` and `[x](javascript:alert(1))` render with no `<script` and
   no `javascript:` in the HTML. Tested in Tasks 3 and 6.
2. **Tag validation.** 21 tags or a 51-character tag gives 422 with the message, and nothing is saved. Tasks 2 and 5.
3. **Tags roll back with the record.** A record update that fails validation leaves the tags unchanged. Tasks 4 and 7.
4. **No renderer.** Without the markdown integration the detail value is the source and `rendered` is false. Tasks 2
   and 5.
5. **Filter scope.** Filtering cars by a tag still applies the resource Scope (the coordinator sees only Acme cars).
   Tasks 4 and 7.

---

### Task 1: Contract and UI

**Files:** `docs/protocol/field.schema.json`, `docs/protocol/README.md`, `pulsar-ui/src/protocol.ts` (regenerated if
generated), `pulsar-ui/src/fields/{MarkdownField,TagsField}.tsx` + tests, `fields/index.ts`, `app.css`.

- Component enum gains `markdown` and `tags`; descriptor gains optional boolean `rendered`.
- `MarkdownField`: Detail renders `value` as HTML when `field.rendered`, else as `whitespace-pre-wrap` text; Form is a
  textarea named by the attribute. Index shows nothing special (field is hidden there).
- `TagsField`: Display shows each name as a chip; Form keeps a list, adds on Enter or comma, removes with a button
  labelled `Remove <name>`, offers `field.options` through a datalist, and submits `name[]` inputs.
- `typedValues` sends tags as a string array (trimmed, empties dropped).
- Tests: rendered vs plain detail; tag add/remove/submit; typedValues for tags.
- Commit `feat(pulsar-ui): markdown and tags fields`.

### Task 2: Go core

**Interfaces — Produces:** `panel.Markdown(label, attribute string) Field`;
`Options.RenderMarkdown func(ctx context.Context, source string) (string, error)`;
`panel.Tags[M any](label, attribute string, suggest func(ctx) ([]string, error), load func(ctx, M) ([]string, error), save func(ctx, M, []string) error) Field`.

- Tests in `pulsar-go/fields_test.go` / demo-free unit tests where possible; HTTP behaviour in Task 4.
- Markdown descriptor: component `markdown`, `rendered` true iff `RenderMarkdown` set; detail value rendered; form
  value source.
- Tags: validation per Global Constraints, saved after the record write in the same transaction (reuse the checklist
  path), hidden on index.
- Commit `feat(pulsar-go): markdown and tags fields`.

### Task 3: Go integrations

**Produces:** `markdown.Install(options *panel.Options)`; `tags.Field[M any](label, attribute, tagType string) panel.Field`;
`tags.Filter[M, U any](key, label, tagType string) panel.Filter[M, U]`.

- Markdown renders with `spatiemarkdown.From(ctx).ToHTML`. Test: script and javascript link are dropped.
- Tags use `tags.From(ctx)` with `Owner{Type: model.MorphName[M](), ID: key}` and `Selection{Type: &tagType}`;
  suggestions are the type's tags by name; filter options are the same, apply `id IN (taggable ids for that tag)`.
- Commit `feat(pulsar-go): optional markdown and tags integrations`.

### Task 4: Go demo

- Seed: features on some cars, languages on drivers, notes on some cars (no backticks; Markdown that renders
  identically in both languages: headings, emphasis, lists).
- Cars: Features (tags) filterable via `tags.Filter`, Notes (markdown). Drivers: Languages.
- Tests `tests/feature/panel_rich_fields_test.go`: detail renders notes HTML; form gets source; saving features
  creates and syncs tags; validation 422s; failed update keeps tags; feature filter respects scope.
- Commit `feat(pulsar-go-demo): markdown and tags`.

### Task 5: Rust core

**Produces:** `Field::markdown(label, column)`; builder `.markdown_renderer(F)` where
`F: Fn(String) -> BoxFuture<laravel::Result<String>>`; `Field::tags(label, attribute, suggest, load, save)` mirroring
Checklist's hook types with `Vec<String>`.

- Same behaviour and messages as Task 2. Commit `feat(pulsar-rust): markdown and tags fields`.

### Task 6: Rust integrations

**Produces:** features `spatie-markdown` (`.markdown()`), `spatie-tags` (`panel::tags::field::<R>(label, attribute,
tag_type)`, `panel::tags::filter::<R>(key, label, tag_type)`).

- Markdown uses `spatie_markdown::MarkdownRenderer` with its defaults (raw HTML escaped). Tags use
  `spatie_tags::Taggable::new(morph, id)` and `Tags`. Commit `feat(pulsar-rust): optional markdown and tags integrations`.

### Task 7: Rust demo

- Mirrors Task 4: migrations for tags, fields, seed, `tests/panel_rich_fields.rs`. Commit
  `feat(pulsar-rust-demo): markdown and tags`.

### Task 8: Conformance and docs

- Scenarios: car detail with notes and features, car form, cars filtered by feature, driver detail.
- Docs `fields` sections for Markdown and Tags in both `resources.md`, `markdown.md`/`tags.md` integration guides,
  skills updated and copied. Migrate and seed both dev databases. Commit `test(conformance): markdown and tags`.
