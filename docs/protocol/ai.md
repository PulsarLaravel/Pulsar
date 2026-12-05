# The assistant

Only when an AI provider is installed (`panel.ai_url` is set). All endpoints are under the signed-in panel routes and
take the usual CSRF header.

## Endpoints

| Method | Path | Answer |
|---|---|---|
| GET | `{p}/ai/conversation?resource={key}` | `{conversation: null \| {id, title, transcript, pending}}`, the admin's latest conversation for that resource (empty key for dashboards) in the current team |
| POST | `{p}/ai/messages` | `{conversation, text, context: {resource, record, search, filters}}` → `text/event-stream` |
| POST | `{p}/ai/conversations/{id}/confirm` | `{decision: "confirm" \| "cancel"}` → `text/event-stream` |

- `conversation` is `null` to start a new one. A conversation of another admin or team is a `404`.
- `text` is required and at most 4000 characters (`422` with `errors.text`).
- Sending while a confirmation waits: `422`, `errors.text` = `Confirm or cancel the waiting action first.`
- Confirming with nothing waiting: `422`, `errors.decision` = `Nothing is waiting for confirmation.`

## Events

Each event's `data` is one JSON object.

| Event | Data |
|---|---|
| `conversation` | `{id}`, always first |
| `text` | `{text}`, a piece of the assistant's reply |
| `tool` | `{type: "tool", id, name, title, blocks, failed}` |
| `confirmation` | `{type: "confirmation", tools: [{id, name, title, arguments}], state: "pending"}` |
| `notice` | `{type: "notice", text}` |
| `done` | `{}`, always last |

## Transcript

A flat list of blocks, oldest first:

- `{type: "user", text}`
- `{type: "text", text}`, the assistant's words
- `{type: "tool", id, name, title, blocks, failed}`; `blocks` use the tool block catalog in `mcp.md`
- `{type: "confirmation", tools, state}` with `state` `pending`, `confirmed` or `cancelled`
- `{type: "notice", text}`: `The assistant can't help with that.`, `The answer was cut off.`,
  `The assistant stopped after 10 steps.` or `The assistant is unavailable right now.`
