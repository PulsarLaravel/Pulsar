# Plan 6a: Tools and the MCP server

First part of plan 6 (6a tools and MCP, 6b the AI panel). The main spec's "Tools: one registry, two surfaces" and
"MCP server" sections are the brief. 6a builds the registry and its first surface, MCP. 6b adds the AI panel, which
reuses the registry and adds the confirmation, metric and streaming parts.

## Decisions

- 2026-12-05: the user said "keep going"; the calls below are mine, made in the same dive-in mode as plan 5.

## Intent

An admin points an agent such as Claude Code at the panel and works with the fleet in plain language: "which cars
are free next weekend at Acme's garage?", "add a driver called Sam Reyes", "take car 4 out of rotation". The agent
can do exactly what that admin could do by clicking, no more, and every write lands in the activity log marked as
coming from MCP.

## Goals

- **One tool registry.** Every resource gets built-in tools with no extra code, generated from its fields, filters
  and actions. An app adds custom tools with a small typed API. 6b's AI panel will use the same registry.
- **An MCP server** at `{panel}/mcp`, speaking MCP over Streamable HTTP.
- **API tokens** that an admin issues and revokes on a Tokens page in the panel. A token acts as its admin, in the
  team that was current when the token was made.
- **Same rules everywhere.** Each tool call goes through the resource's Scope, policies, validation, defaults,
  events, action gate and activity log, exactly like the UI.
- **Identical payloads.** Go and Rust list the same tools with the same schemas and answer calls with the same JSON.
  Conformance covers MCP.

## Non-goals

- The AI panel, conversations, model providers, streaming, confirmation cards and metric blocks (6b).
- MCP resources, prompts, sampling, elicitation, subscriptions, server-sent events and sessions. The server answers
  only the methods below.
- OAuth. Tokens are bearer tokens.
- Uploading media through tools. Image, Images and File fields don't appear in tool schemas.
- Morph-to fields in tool schemas (as in export/import, they need their own design).

## Anti-goals

- An agent doing anything the same admin couldn't do in the UI.
- A token that can be read back after it's issued, or that works after it's revoked.
- Tools or schemas that differ between Go and Rust.

## Approaches

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | The panel speaks the small JSON-RPC subset of MCP itself, as an ordinary route in each framework. | A few hundred lines per language, but it runs through the frameworks' own routing, auth and context, and conformance can compare it. |
| B | Use the official MCP SDKs (Go `modelcontextprotocol/go-sdk`, Rust `rmcp`). | They bring their own HTTP servers and session handling, which don't fit the frameworks' routers, auth or test clients, and they would answer differently in each language. |

Neither framework ships MCP support, so A.

## Tokens

- Table `panel_tokens`: `id`, `user_id` (text), `team_id` (text, nullable), `name`, `token_hash` (SHA-256 hex,
  unique), `last_used_at` (nullable), `created_at`. Both cores ship the migration.
- A token is `panel_` followed by 40 random hex characters. Only its hash is stored. It is shown once, right after it's
  made.
- Tokens page `GET {panel}/tokens` (component `Panel/Tokens`): the signed-in admin's tokens, newest first, as
  `{id, name, team, last_used_at, created_at}`, plus `mcp_url`. `POST {panel}/tokens` with `{name}` (required, at most
  60 characters) makes one and redirects back with flash `token` holding the plain token. `DELETE
  {panel}/tokens/{id}` revokes one of the admin's own tokens; another admin's id is a 404.
- `team` is the team's name, or null without teams.
- The shared `panel` prop gains `tokens_url`: `{panel}/tokens`, or null when MCP isn't enabled. The UI shows an "API
  tokens" link in the user menu when it's set.

## The MCP endpoint

- `POST {panel}/mcp` with a JSON-RPC 2.0 message. `GET` and `DELETE` answer `405`.
- `Authorization: Bearer <token>`. A missing, unknown or revoked token answers `401` with `WWW-Authenticate:
  Bearer`. A token whose admin no longer passes the panel's gate answers `403`. A good token updates `last_used_at`.
- The request runs as the token's admin, in the token's team, with no session.
- Methods:
  - `initialize`: answers `protocolVersion` (the client's if it's one of `2025-11-25`, `2025-06-18`,
    `2025-03-26`, otherwise `2025-11-25`), `capabilities: {tools: {listChanged: false}}`, and `serverInfo:
    {name: <panel name>, version: "0.1.0"}`.
  - `notifications/initialized` and any other notification (no `id`): `202` with no body.
  - `ping`: `{}`.
  - `tools/list`: every tool the admin may use, in registry order. No pagination.
  - `tools/call`: `{name, arguments}`.
- JSON-RPC errors: unparseable JSON `-32700`, not a request object `-32600`, unknown method `-32601`, an unknown
  tool or arguments that aren't an object `-32602`. A batch (array) is `-32600`.

## Tools

Names are lowercase with underscores. A resource's tools are `{key}_{verb}`, with dashes in keys turned into
underscores. Custom tool names match `^[a-z][a-z0-9_]{0,63}$`. A name used twice fails at boot.

Each listed tool has `name`, `title`, `description`, `inputSchema` and `annotations: {readOnlyHint, destructiveHint}`.

| Tool | Listed when | Input | Annotations |
|---|---|---|---|
| `{key}_search` | `view_any` | `search` (string), `page` (integer, at least 1), `filters` (object of filter param to string) | read-only |
| `{key}_get` | `view_any` | `id` (integer, required) | read-only |
| `{key}_create` | `create` | each editable field | not read-only, not destructive |
| `{key}_update` | `view_any` | `id` (required) and each editable field | not read-only, not destructive |
| `{key}_delete` | `view_any` | `id` (required) | destructive |
| `{key}_{action}` | `view_any` and the action gate | `ids` (array of integers, at least one, required) and the action's fields | destructive if the action is |
| custom | its own check | its schema | as declared |

Titles: "Search cars", "Get a car", "Create a car", "Update a car", "Delete a car", and the action's label. Labels
come from the resource's plural and singular names, lowercased. Descriptions name the resource and, for create, list
the required fields.

### Input schemas

JSON Schema objects with `additionalProperties: false`:

| Component | Schema |
|---|---|
| text, markdown | `{type: string}`, `maxLength` from `max` |
| color | `{type: string, pattern: "^#[0-9a-fA-F]{6}$"}` |
| number | `{type: integer}` with `minimum` and `maximum` |
| decimal | `{type: string, pattern: "^-?[0-9]+(\\.[0-9]+)?$"}` |
| date | `{type: string, format: date}` |
| select | `{type: string, enum: [...]}` when its options don't depend on the user, otherwise `{type: string}` |
| belongs_to | `{type: integer, description: "The id of a {singular}."}` |
| tags, checklist | `{type: array, items: {type: string}}` |

Each property's `description` is the field's label, except where the table gives one. `create`'s `required` lists
the required fields. Search's `filters` lists each filter's param names as properties.

### Calls

- A call checks the tool's listing rule first; a refused call is a tool error (below), never a JSON-RPC error.
- `search`: the index query (Scope, filters, search), 25 per page.
- `get`, `update`, `delete`, actions: as the detail page, form, delete button and action route.
- `create`, `update`: arguments are the same JSON the form sends; validation runs as for the form.

### Results

A tool returns a list of blocks. The MCP answer is `{content: [{type: "text", text: <the blocks as JSON>}],
structuredContent: {blocks: [...]}, isError: false}`.

| Block | Shape | Used by |
|---|---|---|
| `text` | `{type, text}` | delete, actions, custom tools |
| `record` | `{type, resource, id, title, values}` | get, create, update |
| `records` | `{type, resource, records: [{id, title, values}], page, per_page, total, last_page}` | search, custom tools |
| `error` | `{type, message, errors}` | failures |

`values` are the detail page's values for `record`, the index row's for `records`. `create` answers `[text "Created
car #13.", record]`, `update` `[text "Saved car #4.", record]`, `delete` `[text "Deleted car #4."]`, an action
`[text <its toast>]`.

A failure answers `isError: true` with one `error` block and its message as the text content:

- validation: message `The given data was invalid.`, `errors` holding every message per field (as a list)
- policy: `This action is unauthorized.`, `errors` `{}`
- missing or out-of-scope record: `No {singular} has the id {id}.`, `errors` `{}`

## Custom tools

A custom tool has a name, title, description, read-only flag, an optional check for who may use it, the resources it
features (6b uses this), an input type and a handler that receives the admin and the input and returns blocks.

- **Go:** `panel.Tool[In, U]{Name, Title, Description, ReadOnly, Features, Can, Handle}`, listed in `Options.Tools`.
  The input schema comes from `In`'s exported fields: `json` names, `panel:"..."` descriptions, `string`, integers,
  `bool`, `date.Date` and slices; a pointer or `omitempty` field is optional, others are required.
- **Rust:** a `Tool` trait (`type User`, `type Input: DeserializeOwned`, `NAME`, `TITLE`, `DESCRIPTION`, `READ_ONLY`,
  `features()`, `schema()`, `can()`, `handle()`), registered with `.tool::<T>()`. `schema()` uses a small builder
  (`panel::schema::object().string("vin", "The vehicle's VIN").integer(...)`), which writes the same JSON the Go
  reflection writes.
- Arguments that don't match the input type are a validation error on the field, `The {name} field is invalid.`, or
  `The {name} field is required.`
- With the permission integration, each custom tool gets a generated permission `use {name}`, and its check requires
  it.

## Activity

Writes made by a tool call log `source: "mcp"` and `tool: "<name>"` in the activity properties, instead of `source:
"panel"`.

## Demo

- The fleet demo enables MCP and adds one custom tool, `find_available_cars` (read-only, featured on cars and
  reservations): `from` and `to` dates, optional `location_id`; it answers a `records` block of the cars in scope with
  no reservation or unavailability overlapping the range, using the existing availability filter.
- The seeder makes no tokens.

## Proof

- Each language's demo tests cover token issue, list, revoke and use; `401`, `403`, `405`; every JSON-RPC error; the
  listing rules per role; each built-in tool's success and failure; a custom tool; activity source; that a coordinator
  can't reach another company's car through any tool.
- Conformance gains scenarios that call MCP with a bearer token for a named user and compare the JSON-RPC answers, and
  the Tokens page.

## Left to the builder

- Where the registry lives in each core, and how resource tools reuse the existing page and form code.
- How conformance scenarios obtain a token (the harness may issue one directly).
