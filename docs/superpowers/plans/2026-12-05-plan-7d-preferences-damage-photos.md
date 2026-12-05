# Plan 7d: Preferences and damage photos Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Actions can take files (append-only media fields), used by check-in's damage photos; executives gain Markdown preferences.

**Architecture:** Each core validates action media fields at boot, serves an action upload endpoint that reuses 5c-2's staging, and appends staged uploads to the record's collection inside the action run's transaction. Demos add a column and fields.

**Tech Stack:** pulsar-go, pulsar-rust, both demos, conformance.

**Spec:** `docs/superpowers/specs/2026-12-05-plan-7d-preferences-damage-photos-design.md`

## Global Constraints

- Upload route `POST {panel}/uploads/{key}/actions/{action}/{field}`; descriptor `upload_url` carries it.
- Boot messages verbatim from the spec. Values `{"upload": token}` only.
- Migrate both dev databases after the schema change.

## Review Focus

1. **A failed run** attaches nothing and keeps the staged files.
2. **Authorization:** the upload endpoint refuses an admin without the action's permission and a non-media field.
3. **Existing photos** stay when check-in appends more.
4. **Bulk runs** can't carry uploads (boot error).

---

### Task 1: Go (panel and demo)

Files: `pulsar-go/actions.go`, `pulsar-go/media.go`, `pulsar-go/panel.go`, `pulsar-go/pages.go` (descriptor), Go demo admin, model, migration; test `pulsar-go-demo/tests/feature/panel_action_media_test.go` and a boot-error test in `pulsar-go`. Commit `feat(pulsar-go): media fields on actions, damage photos and preferences`.

### Task 2: Rust (panel and demo)

Same in Rust; test `pulsar-rust-demo/tests/panel_action_media.rs`. Commit `feat(pulsar-rust): media fields on actions, damage photos and preferences`.

### Task 3: Conformance and docs

Captures for reservation and user detail; docs for action media fields in both packages' docs and skills. Commit `test(conformance): action media`.
