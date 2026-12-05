# Plan 6b: The AI panel

Second part of plan 6 (6a tools and MCP, **6b the AI panel**). The main spec's "AI panel" and "Tools: one registry,
two surfaces" sections are the brief. 6a built the tool registry; 6b gives it a second surface: an assistant inside
the panel.

## Decisions

- 2026-12-05: the user said "keep going"; the calls below are mine, made in the same dive-in mode as plan 5 and 6a.
- From the main spec (the user's): the agent loop runs server-side in each package with streaming to the UI; the
  provider sits behind an interface with Anthropic as the default (Go: the official `anthropic-sdk-go`; Rust: HTTP
  against the Messages API); configuration by env (`ADMIN_AI_PROVIDER`, `ANTHROPIC_API_KEY`, `ADMIN_AI_MODEL`);
  conversations are stored per admin per resource; mutating tools return a confirmation card and run only on
  Confirm; the panel is focused on its resource but every tool the admin may use stays callable.

## Intent

An admin on the Cars page opens the assistant and types "which cars at O'Hare are free this weekend?", or on a car's
page "take this one out of rotation Monday to Wednesday for cleaning". The assistant answers with the same cards and
tables the panel shows, and asks before it changes anything.

## Goals

- **A side panel** on index, detail and lens pages and on dashboards, opened from a button in the page header. It
  knows the page: resource, record, search and filters.
- **Streaming answers.** Text appears as the model writes it; tool results appear as cards.
- **Confirm before writing.** When the model calls a tool that isn't read-only, the loop pauses and the panel shows
  a confirmation card listing the calls. Confirm runs them and the conversation continues; Cancel tells the model the
  admin declined.
- **Conversations are kept.** Reopening the panel on the same resource shows the latest conversation; "New
  conversation" starts another.
- **Same rules as MCP and the UI.** Tool calls go through the registry from 6a, as the signed-in admin, in their
  current team. Writes are logged with `source: ai`, the tool and the conversation id.
- **Identical behaviour.** Go and Rust run the same loop, send the same events and store the same transcript; a
  shared set of scripted conversations proves it.

## Non-goals

- Metric blocks and other new block types; the catalog stays text, record, records, error, plus confirmation.
- Model choice per conversation, attachments, voice, editing past messages.
- Other providers. The interface allows them; only Anthropic ships.

## Anti-goals

- The assistant doing anything the admin couldn't, or writing anything without Confirm.
- An API key or the raw system prompt reaching the browser.
- A history the provider rejects: every assistant turn is stored and replayed unchanged (thinking blocks included),
  and the history is only ever appended to.

## Approaches

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | A manual loop over the Messages API in each core, its state in the database; each HTTP request runs the loop until it ends or pauses for confirmation, streaming events as server-sent events. | We own the loop, but a confirmation can wait across requests and the tools run in-process with the admin's policies. |
| B | The SDK's tool runner. | Rust has no SDK; the runner keeps state in memory, so a pause for Confirm would have to hold the request open. |
| C | Managed Agents. | The tools must run inside the app under its policies and database transactions; a hosted sandbox can't do that without exposing them over the network. |

## Provider

- An interface in each core: given a request (system text, tools, messages as JSON) and a callback for text deltas,
  stream one assistant message and return its content blocks (JSON, unchanged) and stop reason.
- **Anthropic provider** (Go package `panel.local/panel/anthropic` on `anthropic-sdk-go`; Rust module
  `panel::ai::anthropic` on the framework's HTTP client):
  - `POST /v1/messages`, streaming, `anthropic-version: 2026-10-21`.
  - `model` from `ADMIN_AI_MODEL`, default `claude-opus-5-5`; `max_tokens` 16000; `output_config.effort` from
    `ADMIN_AI_EFFORT`, default `medium`; thinking left at the model's default (adaptive).
  - Refusal fallbacks on: beta `server-side-fallback-2026-07-01` with `fallbacks: "default"`.
  - Prompt caching: top-level `cache_control: {type: "ephemeral"}`. The system prompt and tool list are stable for a
    given admin; the page context goes in the user turn, not the system prompt.
  - Tools carry `eager_input_streaming: true`; a tool input that doesn't parse is answered with an error result,
    never run.
  - `FromEnv` returns no provider when `ADMIN_AI_PROVIDER` is `none` or `ANTHROPIC_API_KEY` is empty.
- Both accumulate the stream themselves from the raw events (`content_block_start`, `text_delta`, `thinking_delta`,
  `signature_delta`, `input_json_delta`, `citations_delta`, `message_delta`), so stored content is the API's own JSON.

## The loop

One user turn:

1. Append the user message: a `<context>` text block (below), then the admin's text.
2. Ask the provider. Append its message to the history as returned.
3. By stop reason:
   - `end_turn`, `stop_sequence`: done.
   - `refusal`: show "The assistant can't help with that." and stop.
   - `max_tokens`: show "The answer was cut off." and stop; tool calls in a cut-off message aren't run.
   - `tool_use`: run every read-only call now (each result shown as a tool card). If any call isn't read-only, save
     the results so far and the waiting calls, show a confirmation card, and stop. Otherwise send all results in one
     user message and go to 2.
4. At most 10 provider calls per turn; then "The assistant stopped after 10 steps." and stop.

Confirm runs the waiting calls; Cancel answers each with an error result "The admin cancelled this action." Either
way the results join any saved read-only results in one user message and the loop continues at 2.

Tool results go to the model as the JSON of the tool's blocks, with `is_error` when the tool failed. An unknown tool
name answers `Unknown tool "x".` as an error result.

### Context block

```
<context>
Admin: Ada Admin <admin@fleet.test>
Team: All companies
Page: Cars
Record: car #4, 2024 Tesla Model 3 · FLT-0004
Search: o
Filters: fuel_type=ev
Featured tools: cars_search, cars_get, cars_create, cars_update, cars_delete, cars_take_out_of_rotation, find_available_cars
</context>
```

Lines without a value are left out. Featured tools are the page resource's tools plus custom tools that feature it,
among those the admin may use; on a dashboard, none.

### System prompt

Fixed text naming the panel, saying the assistant acts as the signed-in admin through tools only, should look things
up rather than guess, asks before acting on ambiguous requests, keeps answers short, and that each user message starts
with a context block. The exact text is shared by both cores.

## Storage

- `panel_conversations`: `id`, `user_id`, `team_id` (nullable), `resource` (key, empty for dashboards), `title` (the
  first message, at most 60 characters), `pending` (JSON, nullable), `created_at`, `updated_at`.
- `panel_messages`: `id`, `conversation_id`, `role` (`user` or `assistant`), `content` (the API content, JSON),
  `display` (the transcript blocks, JSON), `created_at`.
- A conversation belongs to its admin and team; anyone else gets a 404.

## Endpoints and events

All under the panel's signed-in routes, JSON in, CSRF as usual.

- `GET {panel}/ai/conversation?resource=cars` → `{conversation: null | {id, title, transcript, pending}}`, the
  admin's latest conversation for that resource in the current team.
- `POST {panel}/ai/messages` with `{conversation, text, context: {resource, record, search, filters}}` → a
  `text/event-stream`. `conversation` is null to start one. `text` is required, at most 4000 characters. A
  conversation with a pending confirmation answers 422 `Confirm or cancel the waiting action first.`
- `POST {panel}/ai/conversations/{id}/confirm` with `{decision: "confirm" | "cancel"}` → the same stream. Without a
  pending confirmation: 422 `Nothing is waiting for confirmation.`

Events, each `data` a JSON object:

| Event | Data |
|---|---|
| `conversation` | `{id}` (first) |
| `text` | `{text}`, a delta of the assistant's reply |
| `tool` | `{type: "tool", id, name, title, blocks, failed}` |
| `confirmation` | `{type: "confirmation", tools: [{id, name, title, arguments}], state: "pending"}` |
| `notice` | `{type: "notice", text}` (refusal, cut-off, step limit, provider failure) |
| `done` | `{}` (last) |

A provider failure ends the stream with a notice "The assistant is unavailable right now." and is logged; nothing
partial is stored.

The transcript is a flat list of blocks: `{type: "user", text}`, `{type: "text", text}`, tool blocks, confirmation
blocks (with `state` `pending`, `confirmed` or `cancelled`) and notices.

## Contract

The shared `panel` prop gains `ai_url`: `{panel}/ai`, or null without a provider. The UI shows the assistant button
only when it's set.

## Demo

Both demos install the Anthropic provider from env. Without `ANTHROPIC_API_KEY` the panel has no assistant, so tests
and conformance run without a key; the tests use a scripted provider.

## Proof

- Shared fixtures in `conformance/fixtures/ai/`: each holds a page context, the user's text, the scripted provider
  turns and the expected events, transcript and stored API messages. Both languages' tests replay every fixture.
- Tests for: streaming text, read-only tools, confirm and cancel, refusal, cut-off, the step limit, an unknown tool, a
  provider failure, ownership 404s, the 422s, activity `source: ai`, and that the context block and tool list follow
  the admin's permissions.
- Each Anthropic provider is tested against a recorded stream (Go: a local server; Rust: the client fake): the request
  body and headers it sends, and the message it accumulates.
- Conformance: `ai_url` and the conversation endpoint.

## Left to the builder

- How the SSE response is produced in each framework.
- The UI's layout of the panel, within the existing design.
