# URL Field, Calendar Links and Opening Hours Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A URL field in the panel, used by the demo for company websites, calendar links on reservations, and a
summary of a location's opening hours.

**Architecture:** The field is a new component in the contract, the UI and both cores; the demo uses it through
column-backed and computed fields with the Spatie Calendar Links and Opening Hours ports.

**Tech Stack:** pulsar-ui, Go, Rust; `calendar-links-go` v0.1.0, `spatie-calendar-links` 1.0.1.

**Spec:** `docs/superpowers/specs/2026-12-05-plan-7b-url-field-calendar-hours-design.md`

## Global Constraints

- Messages, formats and labels exactly as the spec; identical in Go and Rust.
- No code comments; `panel` name in code; guard clauses; no single-letter names.

## Review Focus

1. **Unsafe links.** `javascript:` and other schemes are refused on save, and the UI only links `http(s)` values.
2. **Timezones.** Calendar links use the location's timezone, not UTC or the server's.
3. **Closed days and split days** in the hours summary.

---

### Task 1: Contract and UI — `url` component, `link_text`, display and form; tests. Commit `feat(pulsar-ui): url field`.
### Task 2: Go — `panel.URL`, validation, tool schema; demo website, hours, calendar links; tests. Commit `feat(pulsar-go): url field, calendar links and opening hours`.
### Task 3: Rust — the same. Commit `feat(pulsar-rust): url field, calendar links and opening hours`.
### Task 4: Conformance and docs. Commit `test(conformance): url field`.
