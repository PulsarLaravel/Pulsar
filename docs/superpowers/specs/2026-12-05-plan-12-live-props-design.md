# Plan 12: Live props by default

## Intent

The user asked: "Ok, lets work on doing everything with intertia live props by default. If the dev wants to turn it off they should use live(false) to turn it off."

Panel pages should refresh on their own when the data behind them changes, from anywhere in the app. Developers get this without writing anything, and turn it off with `live(false)`.

## Goals

- Index pages, lens pages, detail pages (the record and every relation card) and dashboards are Inertia live props by default.
- Every write to a model that a panel resource registers (create, update, delete, from the panel or anywhere else in the app) tells subscribed browsers to reload.
- Pulsar authorizes its own channels, so the app's channel routes are untouched.
- `live(false)` turns live props off for the whole panel, one resource, or one dashboard.
- Go and Rust pages are identical, including `liveProps`, and conformance proves it.

## Non-goals

- Forms are not live: a reload under someone's typing would clobber their edits.
- No per-record channels. A detail page listens to its resource's channel, so it may reload when a sibling record changes.
- No payload data. Broadcasts carry `{}`, and the client does an authorized partial reload.
- No browser flow against a real Reverb server.

## Anti-goals

- Leaking data or record contents to someone who can't see the resource.
- Failing a save because broadcasting failed.
- Breaking apps without Reverb: when broadcasting isn't Reverb, nothing changes from today.

## Design

**When live is on.** Live is on for a page when all of these hold:

- the panel isn't `live(false)`, and `ADMIN_LIVE` isn't `false` (the user asked for a global off switch so that no one has to pay for a Reverb resource on Laravel Cloud);
- the resource or dashboard isn't `live(false)`;
- `BROADCAST_CONNECTION` is `reverb` and `REVERB_APP_KEY` is set.

Otherwise pages carry no `liveProps` and nothing broadcasts.

**Event.** One-off broadcast `panel.changed` with payload `{}` on two private channels:

- `panel.{resource key}`;
- `panel`, the panel-wide channel that dashboards use.

It is sent with the queued `Send`, so it follows the app's broadcast queue.

**Writes.** For every registered resource, Pulsar listens to its model's `Created`, `Updated` and `Deleted` events (Go `model.Created[M]` and so on through `app.Listeners`; Rust `Dispatcher::listen` through `app.events()`), then broadcasts. A broadcast error is reported and doesn't fail the write.

**Live props per page.** Every listener is on event `panel.changed`.

| Page | Prop | Channel |
| --- | --- | --- |
| ResourceIndex | `rows`, `pagination` | `panel.{key}` |
| Lens | `rows`, `pagination` | `panel.{key}` |
| ResourceDetail | `record` | `panel.{key}` |
| ResourceDetail | `relations.{attribute}` | `panel.{related key}` |
| Dashboard | `metrics` | `panel` (only when a dashboard is shown) |

**Channel authorization.** `POST {panel path}/broadcasting/auth` sits in the signed-in, gated group:

- `panel`: allowed, because the gate already passed;
- `panel.{key}`: allowed when the resource exists and the user passes its ViewAny.

Anything else gets a 403.

**Shared prop.** `panel.live` is null when live is off at panel level or broadcasting isn't Reverb. Otherwise:

```json
{ "key": "…", "host": "…", "port": 8080, "scheme": "http", "auth_endpoint": "/admin/broadcasting/auth" }
```

It is filled from `REVERB_APP_KEY`, `REVERB_HOST` (default `localhost`), `REVERB_PORT` (default 8080) and `REVERB_SCHEME` (default `http`).

**Client.**
- `createInertiaApp({ live })` uses `echoLive` from `@inertiajs/core/echo` with a `resolve` function.
- `resolve` builds one Laravel Echo instance (Reverb broadcaster, pusher-js) from the current page's `panel.live`, the first time a live prop subscribes.
- This lazy step lets a session that starts on the login page still go live after signing in.

**Opt-out API.**
- **Go:**
  - panel: `options.Live(false)` (a method on `*Options`);
  - resource: `panel.Resource[M, U]{…}.Live(false)`;
  - dashboard: `panel.Dashboard{…}.Live(false)`.
- **Rust:**
  - panel: `PanelServiceProvider::live(false)`;
  - resource: `const LIVE: bool = false;` on the `Resource` trait;
  - dashboard: `Dashboard::live(false)`.

## Approaches considered

1. **Model events, one-off broadcasts and a Pulsar-owned auth route.** Chosen. It catches writes from anywhere and needs no app wiring.
2. **Broadcast only from Pulsar's own handlers.** Simpler, but it misses writes from the app, queue jobs and the AI tools.
3. **Public channels with no auth.** No auth code, but anyone could watch change timing and resource names.

## Rulings (my calls, recorded for the user)

- Rust resources opt out with `const LIVE: bool = false`, matching `GROUP`, `ICON` and `ADMIN`, rather than a `live(false)` call. Cost if wrong: renaming a const.
- One channel per resource, not per record. Cost if wrong: extra reloads on busy resources.
- Live requires Reverb configuration. Without it pages are unchanged. Cost if wrong: developers on `log` see no live metadata to debug.
- Broadcasts don't exclude the writer's socket. Their page reloads once more. Cost if wrong: one redundant partial reload.
