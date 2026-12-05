# Plan 11: Hardening Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Clean builds, field rules with a timezone rule in the demos, and the intermittent failure chased.

**Spec:** `docs/superpowers/specs/2026-12-05-plan-11-hardening-design.md`

## Global Constraints

- Message verbatim: `The timezone field must be a valid timezone.`
- Go and Rust payloads identical.

## Review Focus

1. **Rules on partial updates** run only for fields present in the request.
2. **The HTTP fake** in the error test must actually serve the response.

---

### Task 1: Warnings
Fix Clippy warnings in `pulsar-rust` (all features) and the demo tests. Commit `chore(pulsar-rust): clippy clean`.

### Task 2: Field rules and the timezone rule
Core `Rule` in both; demo timezone rule; tests in both demos; docs. Commit `feat: field rules; locations check their timezone`.

### Task 3: The intermittent failure
Repeated runs; fix or record. Commit if anything changes.
