# Tools and MCP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A tool registry (built-in resource tools plus typed custom tools) served over MCP at `{panel}/mcp`, with
per-admin API tokens managed on a Tokens page, identical in Go and Rust.

**Architecture:** Each core gains a registry built at boot from its resources and custom tools, a JSON-RPC handler
for the MCP subset, and a token store. Resource tools call the same code paths as the pages, form and action routes.
MCP is opt-in per panel because the token route must load the app's user type.

**Tech Stack:** pulsar-ui (React, vitest), Go (`go.laravel.com` v0.2.0), Rust (`laravel-rust` 0.2.0).

**Spec:** `docs/superpowers/specs/2026-12-05-plan-6a-tools-mcp-design.md`

## Global Constraints

- Enabling: Go `options.MCP = panel.MCP[models.User]()`; Rust `.mcp()` on the provider. Without it there's no
  `/mcp`, no `/tokens` and `tokens_url` is null; everything else behaves as before.
- Token format `panel_` + 40 hex; SHA-256 hex stored; shown once via flash `token`.
- Protocol versions `2025-11-25`, `2025-06-18`, `2025-03-26`; `serverInfo.version` `"0.1.0"`.
- Tool names, titles, schemas, block shapes and messages exactly as the spec's tables.
- Go and Rust answers identical; conformance compares MCP answers.
- No code comments; `panel` name in code; guard clauses; no single-letter names.

## Review Focus

1. **No privilege through tools.** A coordinator can't get, update, delete or run an action on another company's car
   by id, and a viewer can't create. Tasks 3 and 6.
2. **Token lifecycle.** A revoked token answers 401; another admin's token id can't be revoked; the plain token is
   never in a page prop after the flash. Tasks 2 and 5.
3. **Team context.** A token made in Acme's team acts in Acme's team even if the admin later switches teams in the
   browser. Tasks 2 and 5.
4. **Schema parity.** The custom tool's Go reflection and Rust builder write identical `inputSchema`. Tasks 4, 7, 8.
5. **Malformed input.** Batches, non-object params, wrong argument types and unknown tools answer the right JSON-RPC
   or tool error, never a 500. Tasks 2–3, 5–6.

---

### Task 1: Contract and UI

- `docs/protocol/tokens.schema.json` + example `Panel-Tokens.json`; shared `panel` gains `tokens_url`.
- `docs/protocol/mcp.md`: endpoint, auth, methods, tool naming, schema mapping, blocks, errors (from the spec).
- UI: `pages/Panel/Tokens.tsx` (list, create form, plain token shown once from `flash.token` with a copy button,
  revoke with confirmation), "API tokens" link in the user menu when `tokens_url` is set.
- Tests: list renders, create posts `{name}`, flash token shown, revoke sends DELETE, link hidden when null.
- Commit `feat(pulsar-ui): api tokens page`.

### Task 2: Go tokens and the MCP endpoint

**Produces:** `panel.MCP[U any]() *MCPConfig`; `Options.MCP`; `panel.IssueToken(ctx, user any, name string)
(string, error)` (for tests and conformance); migration `panel_tokens`.

- Tokens page, create, revoke; `tokens_url`; bearer middleware (`auth.Via`) with gate, team from token,
  `last_used_at`; `POST /mcp` with initialize, ping, notifications, JSON-RPC errors, empty `tools/list`.
- Tests `pulsar-go-demo/tests/feature/panel_mcp_test.go`.
- Commit `feat(pulsar-go): api tokens and the mcp endpoint`.

### Task 3: Go resource tools

- Registry of built-in tools per resource, listing rules, input schemas, calls through existing code, result and
  error blocks, activity `source: mcp` and `tool`.
- Tests `panel_tools_test.go`.
- Commit `feat(pulsar-go): resource tools`.

### Task 4: Go custom tools and demo

**Produces:** `panel.Tool[In, U]`, `Options.Tools`, `panel.Text`, `panel.Records` block helpers; permission integration
`use {tool}`.

- Reflection schema; argument decoding errors; demo `find_available_cars`; demo enables MCP (and the Go dev database
  is migrated).
- Commit `feat(pulsar-go): custom tools`.

### Task 5: Rust tokens and the MCP endpoint

**Produces:** `.mcp()`; `panel::issue_token(user, name)`; migration.

- Mirrors Task 2. Tests `pulsar-rust-demo/tests/panel_mcp.rs`. Commit `feat(pulsar-rust): api tokens and the mcp endpoint`.

### Task 6: Rust resource tools

- Mirrors Task 3. Tests `panel_tools.rs`. Commit `feat(pulsar-rust): resource tools`.

### Task 7: Rust custom tools and demo

**Produces:** `panel::Tool` trait, `.tool::<T>()`, `panel::schema` builder, block helpers; permission `use {tool}`.

- Mirrors Task 4 (Rust dev database migrated). Commit `feat(pulsar-rust): custom tools`.

### Task 8: Conformance and docs

- Harness: a scenario with `bearer: <email>` issues a token for that user and sends it; scenarios for initialize,
  tools/list per role, each built-in tool, the custom tool, errors, the Tokens page.
- Docs `mcp.md` and `tools.md` in both packages, installation, skills (copied into the demos).
- Commit `test(conformance): tools and mcp`.
