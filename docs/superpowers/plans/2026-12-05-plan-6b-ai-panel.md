# AI Panel Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An assistant side panel that streams answers, calls the 6a tool registry as the signed-in admin, pauses for
confirmation before writes, and keeps conversations, identical in Go and Rust.

**Architecture:** Each core gains an `AIProvider` interface, two tables, three endpoints and a manual agent loop whose
state lives in the database. Anthropic providers ship as a Go subpackage and a Rust module. The UI reads the SSE
stream with `fetch`.

**Tech Stack:** pulsar-ui (React, vitest), Go (`github.com/anthropics/anthropic-sdk-go/v2` v2.18.0), Rust
(`laravel-rust` HTTP client).

**Spec:** `docs/superpowers/specs/2026-12-05-plan-6b-ai-panel-design.md`

## Global Constraints

- Model default `claude-opus-5-5`, effort `medium`, `max_tokens` 16000, `anthropic-version: 2026-10-21`, beta
  `server-side-fallback-2026-07-01` with `fallbacks: "default"`, top-level `cache_control`, `eager_input_streaming`.
- Messages, event names, transcript blocks, context block and system prompt exactly as the spec, the same in both cores.
- History is append-only; assistant content is stored and replayed exactly as returned.
- A panel without a provider has `ai_url: null` and no `/ai` routes; everything else as before.
- No code comments; `panel` name in code; guard clauses; no single-letter names.

## Review Focus

1. **No write without Confirm.** A mutating call in the same turn as read-only calls still waits. Tasks 3 and 5.
2. **Ownership.** Another admin's or another team's conversation is a 404 on every endpoint. Tasks 3 and 5.
3. **Replay safety.** Thinking blocks and signatures survive storage byte for byte. Tasks 3–6.
4. **Bad provider output.** Unparseable tool input, unknown tools, `max_tokens` with a half tool call, refusals and
   provider errors never run a tool or leave a half-stored turn. Tasks 3–6.
5. **Parity.** Every shared fixture passes in both cores. Tasks 3 and 5.

---

### Task 1: Contract and UI

- `ai_url` on the shared `panel` prop (schema, examples, README); `docs/protocol/ai.md` (endpoints, events,
  transcript blocks).
- UI: `AssistantPanel` (header button when `ai_url` is set; loads the conversation; sends with `fetch`, parses SSE,
  appends deltas and blocks; confirmation card with Confirm/Cancel; New conversation; shows 422 messages).
- Tests with a mocked `fetch`. Commit `feat(pulsar-ui): ai panel`.

### Task 2: Go core

**Produces:** `panel.AIProvider` (`Respond(ctx, AIRequest, func(string)) (AIResponse, error)`), `Options.AI`;
migrations `panel_conversations`, `panel_messages`; routes; the loop; `panel.ToolCall` gains the conversation.

- Scripted provider and the shared fixtures in `conformance/fixtures/ai/` (written here, replayed in Task 5).
- Tests `pulsar-go-demo/tests/feature/panel_ai_test.go`. Commit `feat(pulsar-go): ai panel`.

### Task 3: Go Anthropic provider and demo

**Produces:** `anthropic.Provider(Config)`, `anthropic.FromEnv(env)` in `panel.local/panel/anthropic`.

- Raw-event accumulator; tests against a local server replaying a recorded stream. Demo wiring (`options.AI =
  anthropic.FromEnv(...)`), migrated dev database. Commit `feat(pulsar-go): anthropic provider`.

### Task 4: Rust core

**Produces:** `panel::ai::{Provider, Request, Response}`, `.ai(provider)`; migrations; routes; loop.

- Mirrors Task 2, replaying the same fixtures. Tests `pulsar-rust-demo/tests/panel_ai.rs`.
  Commit `feat(pulsar-rust): ai panel`.

### Task 5: Rust Anthropic provider and demo

**Produces:** `panel::ai::anthropic::{provider, from_env}`.

- Mirrors Task 3 with the HTTP client fake. Commit `feat(pulsar-rust): anthropic provider`.

### Task 6: Conformance and docs

- Scenarios for `ai_url` and the conversation endpoint; docs `ai.md` in both packages, installation, skills.
- Commit `test(conformance): ai panel`.
