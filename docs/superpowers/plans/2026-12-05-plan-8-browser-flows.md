# Plan 8: Browser flows Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Run the main spec's UI-level flows in Chromium against both demos.

**Architecture:** Playwright Test in `conformance/e2e/`, two projects sharing spec files; each demo is served from a scratch database by a start script; a Node stub speaks the Messages API stream for the AI flow.

**Tech Stack:** @playwright/test 1.65, Node, both demos, both providers.

**Spec:** `docs/superpowers/specs/2026-12-05-plan-8-browser-flows-design.md`

## Global Constraints

- Never touch the dev databases: every server command runs with `DATABASE_URL` set to a scratch file.
- Ports: stub 8790, Go 8791, Rust 8792. Seed: `fleet` then `demo-admin`. Sign-in `admin@fleet.test` / `password`.
- One worker; each flow uses its own records (13, 20, car 3, 16).

## Review Focus

1. **Scratch database:** a start script that falls back to the dev database would wipe it.
2. **Flakiness:** waits on visible text, not timeouts.
3. **The stub** must stream the exact event shapes both providers parse.

---

### Task 1: ANTHROPIC_BASE_URL in both providers

Test-first in `pulsar-go/anthropic` and `pulsar-rust/src/ai/anthropic.rs`. Commit `feat: providers read ANTHROPIC_BASE_URL`.

### Task 2: Harness and flows

`conformance/e2e/{playwright.config.ts,serve.mjs,stub-model.mjs,flows.spec.ts}`, `conformance/package.json` (dev dependency, `e2e` script). Run `npm run e2e` → all flows pass in both projects. Commit `test(conformance): browser flows`.

### Task 3: Docs

`conformance/README.md` section on the browser flows. Commit `docs(conformance): browser flows`.
