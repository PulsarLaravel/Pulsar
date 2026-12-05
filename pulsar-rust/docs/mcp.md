# MCP

The panel can serve the Model Context Protocol, so an agent such as Claude Code works with your data through the same
tools, policies and validation as an admin in the browser. See [Tools](tools.md) for what it can call.

## Enable it

```rust
panel::PanelServiceProvider::new()
    .mcp()
```

`mcp()` needs your user to be a model with a `u64` key. It adds:

- the `panel_tokens` migration (run `laravel migrate`)
- an **API tokens** page at `{path}/tokens`, linked from the sidebar
- the MCP endpoint, `POST {path}/mcp`

## Tokens

An admin makes a token on the API tokens page. The plain token (`panel_` and 40 hex characters) shows once; only its
SHA-256 hash is stored. A token acts as the admin who made it, in the team that was current then. If the admin
leaves that team or stops passing the panel's `gate`, the token answers `403`. Revoking it answers `401` from then on.

Issue one from code with `panel::issue_token(&user_id, Some(team), name).await`, for example in a seeder or a test.

## Connect an agent

```sh
claude mcp add --transport http fleet https://example.com/admin/mcp \
  --header "Authorization: Bearer panel_…"
```

The endpoint speaks MCP over Streamable HTTP with JSON answers: `initialize`, `ping`, `tools/list` and `tools/call`.
It has no sessions or server-sent events. Writes made through it land in the activity log with `source: mcp` and the
tool's name.
