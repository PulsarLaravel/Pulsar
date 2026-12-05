# Global Search Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One search box that finds records across every resource the admin may see, identical in Go and Rust.

**Architecture:** A JSON endpoint in each core reuses each resource's scoped search query (the list page's) with a
limit, filters by the `view` policy and groups by resource. The UI calls it from a sidebar combobox.

**Tech Stack:** pulsar-ui (React, vitest), Go, Rust.

**Spec:** `docs/superpowers/specs/2026-12-05-plan-7a-global-search-design.md`

## Global Constraints

- Endpoint shape, the two-character minimum and the 5-per-resource cap exactly as the spec.
- No code comments; `panel` name in code; guard clauses; no single-letter names.

## Review Focus

1. **Scope.** A coordinator searching "FLT" sees only Acme's cars. Tasks 2 and 3.
2. **View policy.** A record whose `view` refuses is left out, even when the list page would show it. Tasks 2–3.
3. **LIKE characters.** `%` matches nothing extra. Tasks 2–3.
4. **Cap before the policy filter.** Five visible results are found even when earlier matches are refused. Tasks 2–3.

---

### Task 1: Contract and UI
- README route and JSON shape; `GlobalSearch` component in the sidebar; tests. Commit `feat(pulsar-ui): global search`.

### Task 2: Go
- `GET {path}/search`; `Resource.HideFromGlobalSearch`; tests `panel_search_test.go`. Commit `feat(pulsar-go): global search`.

### Task 3: Rust
- Same; `Resource::GLOBALLY_SEARCHABLE`; tests `panel_search.rs`. Commit `feat(pulsar-rust): global search`.

### Task 4: Conformance and docs
- Scenarios; docs in both packages' `resources.md`; skills. Commit `test(conformance): global search`.
