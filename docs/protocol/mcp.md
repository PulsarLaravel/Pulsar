# MCP

The panel serves the Model Context Protocol at `POST {p}/mcp` when MCP is enabled. It answers the tool methods only.

## Requests

- One JSON-RPC 2.0 message per request. `GET` and `DELETE` answer `405`.
- `Authorization: Bearer <token>`, a token from the Tokens page. A missing, unknown or revoked token answers `401`
  with `WWW-Authenticate: Bearer`. A token whose admin fails the panel's gate answers `403`.
- The call runs as the token's admin, in the team that was current when the token was made, with no session.

| Method | Result |
|---|---|
| `initialize` | `{protocolVersion, capabilities: {tools: {listChanged: false}}, serverInfo: {name, version: "0.1.0"}}`. `protocolVersion` is the client's when it is `2025-11-25`, `2025-06-18` or `2025-03-26`, otherwise `2025-11-25`. |
| notifications (no `id`) | `202`, no body |
| `ping` | `{}` |
| `tools/list` | `{tools: [...]}`, every tool the admin may use |
| `tools/call` | `{name, arguments}` → a tool result |

Errors: unparseable JSON `-32700`; a batch or a non-request `-32600`; an unknown method `-32601`; an unknown tool or
non-object arguments `-32602`.

## Tools

Each tool is `{name, title, description, inputSchema, annotations: {readOnlyHint, destructiveHint}}`. A resource
`cars` has `cars_search`, `cars_get`, `cars_create`, `cars_update`, `cars_delete` and one tool per action
(`cars_take_out_of_rotation`); dashes become underscores.

| Tool | Listed when | Input |
|---|---|---|
| `_search` | `view_any` | `search`, `page`, `filters` (filter param → string) |
| `_get` | `view_any` | `id` |
| `_create` | `create` | each editable field; required fields are required |
| `_update` | `view_any` | `id` and each editable field |
| `_delete` | `view_any` | `id` |
| action | `view_any` and the action gate | `ids` and the action's fields |

Field schemas: text and markdown `string` (`maxLength`), color `string` with a hex pattern, number `integer`
(`minimum`, `maximum`), decimal `string` with a decimal pattern, date `string` `format: date`, select `string` with
`enum` when its options are fixed, belongs-to `integer`, tags and checklist arrays of strings. Media and morph-to
fields are left out. Every schema has `additionalProperties: false`.

## Results

`{content: [{type: "text", text: <JSON of the blocks>}], structuredContent: {blocks}, isError}`.

| Block | Shape |
|---|---|
| `text` | `{type, text}` |
| `record` | `{type, resource, id, title, values}` (detail values) |
| `records` | `{type, resource, records: [{id, title, values}], page, per_page, total, last_page}` (index values, 25 per page) |
| `error` | `{type, message, errors}` |

A failed call has `isError: true` and one `error` block: `The given data was invalid.` with every message per field,
`This action is unauthorized.`, or `No {singular} has the id {id}.`

Writes made by a tool log `source: "mcp"` and `tool` in the activity properties.
