# The assistant

With an AI provider installed, every list, detail and dashboard page gets an **Assistant** button. The assistant
answers in a side panel, streams its reply, and works through the same [tools](tools.md) an agent gets over MCP, as
the signed-in admin in their current team. It asks before it changes anything: a tool that isn't read-only shows a
confirmation card and runs only on **Confirm**.

## Install

```rust
panel::PanelServiceProvider::new()
    .ai_from_env(panel::ai::anthropic::from_env)
```

```dotenv
ADMIN_AI_PROVIDER=anthropic   # or none
ANTHROPIC_API_KEY=sk-ant-...
ADMIN_AI_MODEL=claude-opus-5-5
ADMIN_AI_EFFORT=medium
ANTHROPIC_BASE_URL=           # optional: another endpoint, such as a proxy or a local stub
```

Without a key (or with `ADMIN_AI_PROVIDER=none`) there's no assistant and nothing else changes. Run `laravel migrate`
once for the `panel_conversations` and `panel_messages` tables.

The provider calls the Messages API with the framework's HTTP client: streaming, adaptive thinking, the effort you
set, prompt caching and server-side refusal fallbacks. In tests, set `ADMIN_AI_PROVIDER=none` so a developer's key
never reaches the API.

## What it knows

Each message carries the page the admin is on: their name and team, the resource, the record, the search and
filters, and the tools that page features. Every tool the admin may use stays callable, so "find a free car for
Friday and reserve it" works from any page. Writes it makes are logged with `source: ai`, the tool and the
conversation id.

## Conversations

Conversations are kept per admin, team and resource; reopening the panel shows the latest, and **New conversation**
starts another. A turn stops after 10 model calls.

## Your own provider

Implement `panel::ai::Provider` and pass it with `.ai(provider)`:

```rust
pub trait Provider: Send + Sync + 'static {
    fn respond<'a>(&'a self, request: Request, text: TextSink<'a>) -> BoxFuture<'a, laravel::Result<Response>>;
}
```

`request.messages` and `response.content` use the Messages API's JSON. Return the assistant's content blocks exactly
as produced, await `text` for each piece of reply text, and list in `invalid` the ids of tool calls whose input didn't
parse.
