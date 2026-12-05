# Plan 9: Translatable fields Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A translatable wrapper for text and Markdown fields, backed by Spatie's ports, used for a location's pickup instructions.

**Architecture:** Contract adds `locales` to the field descriptor; the UI wraps the inner component per locale; each core validates and stores a locale map in a JSON column and asks the optional integration for the list display.

**Tech Stack:** pulsar-ui, pulsar-go (+ `panel.local/panel/translatable`), pulsar-rust (+ feature `spatie-translatable`), both demos, conformance.

**Spec:** `docs/superpowers/specs/2026-12-05-plan-9-translatable-design.md`

## Global Constraints

- Messages verbatim from the spec. Descriptor key `locales`. Default locale first.
- Migrate both dev databases (with their real `DATABASE_URL`, never `migrate:fresh`).
- Seed: location 1 pickup instructions `{"en": "Meet your driver at door 5E, arrivals level.", "fr": "Retrouvez votre chauffeur à la porte 5E, niveau des arrivées."}` in both seeds.

## Review Focus

1. **A missing translation** on the list falls back (Spatie fallback) rather than showing blank.
2. **Partial updates** that omit the field keep its translations.
3. **Markdown** renders per locale and never renders a script.
4. **An unknown locale key** is refused, not silently stored.

---

### Task 1: Contract and UI
`docs/protocol/field.schema.json` (`locales`), `pulsar-ui/src/fields/` wrapper + tests; `npm run -s protocol:types`, `npm run -s build`. Commit `feat(pulsar-ui): translatable fields`.

### Task 2: Go
Core wrapper, integration package, demo (model, migration, seed, field), tests `pulsar-go-demo/tests/feature/panel_translatable_test.go`. Commit `feat(pulsar-go): translatable fields`.

### Task 3: Rust
Same; tests `pulsar-rust-demo/tests/panel_translatable.rs`. Commit `feat(pulsar-rust): translatable fields`.

### Task 4: Conformance and docs
Scenarios, docs and skills in both packages. Commit `test(conformance): translatable fields`.
