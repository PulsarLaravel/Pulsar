# Plan 10: Fresh install Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prove, in CI-style browser flows, that the documented minimal install works in untouched `laravel new` apps, and make it work.

**Architecture:** A default local-only gate in each core; a start script that rebuilds the fresh scaffolds from git and applies the documented install; two Playwright projects.

**Spec:** `docs/superpowers/specs/2026-12-05-plan-10-fresh-install-design.md`

## Global Constraints

- The fresh apps live in the OS temp directory, with scratch databases. Ports: fresh Go 8795, fresh Rust 8796.
- The script applies only what the Quick start documents.

## Review Focus

1. **Production safety:** without a gate, a non-local environment still refuses everyone.
2. **The script edits** must fail loudly if a scaffold file changes shape, never silently skip a step.

---

### Task 1: Default local gate
Go `pulsar-go/panel.go`, Rust `pulsar-rust/src/lib.rs`; tests: a demo panel with no gate in the test environment answers 403 (both demos). Commit `feat: panels without a gate admit signed-in users locally`.

### Task 2: Fresh-install flows and Quick start
`conformance/e2e/fresh.mjs`, `conformance/e2e/fresh.e2e.ts`, `playwright.config.ts` projects; Quick start in both `installation.md`. Commit `test(conformance): fresh install flows`.
