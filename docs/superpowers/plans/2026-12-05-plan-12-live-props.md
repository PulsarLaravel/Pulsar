# Live Props by Default Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Panel index, lens, detail and dashboard pages are Inertia live props by default. Every write to a resource's model broadcasts a reload, and `live(false)` opts out.

**Architecture:**
- Each core decides "live" per page from the panel flag, the resource or dashboard flag, and the Reverb config.
- It marks data props live on private channels `panel.{key}` and `panel`.
- It broadcasts `panel.changed` from model events and authorizes its own channels under the panel path.
- The UI wires Inertia's Echo transport lazily from the shared `panel.live`.

**Tech Stack:**
- Go: `go.laravel.com` v0.2.0 (`inertia`, `broadcast`, `routing.Channels`, `model` events).
- Rust: laravel-rust 0.2.0 (`inertia::live`, `broadcast::private`, `Channels`, `Dispatcher`).
- UI: React with `@inertiajs/react` 3.11, `laravel-echo` and `pusher-js`.

**Spec:** `docs/superpowers/specs/2026-12-05-plan-12-live-props-design.md`

## Global Constraints

- Go and Rust payloads are identical, including `liveProps`.
- Event name `panel.changed`, payload `{}`. Channels: private `panel.{key}`, private `panel`.
- Live requires `BROADCAST_CONNECTION=reverb` and a non-empty `REVERB_APP_KEY`.
- `panel.live` shape: `{key, host, port, scheme, auth_endpoint}` or null. `port` is a number.
- Auth route: `POST {path}/broadcasting/auth`.
- Code style:
  - no comments;
  - no single-letter names, except Go's `t` and `fake`;
  - guard clauses;
  - ternaries split across lines;
  - commit to main with the `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` footer.

## Review Focus

- A user without ViewAny on a resource asks to join `private-panel.{key}`: they get a 403.
- A broadcast failure during a save: the save still succeeds.
- `live(false)` on a resource: its pages carry no `liveProps`, and other resources stay live.
- Without Reverb config: pages carry no `liveProps`, and `panel.live` is null.
- A session that starts on the login page: Echo is created on the first subscription after sign-in.

---

### Task 1: Contract

**Files:**
- Modify: `docs/protocol/shared.schema.json`. Add `panel.live`, a nullable object with required `key`, `host`, `port` (integer), `scheme` and `auth_endpoint`.
- Regenerate: `pulsar-ui/src/protocol.ts` (`npm run -s protocol:types`).

- [ ] Edit the schema, regenerate the types, run `npx tsc --noEmit` in `pulsar-ui`, then commit.

### Task 2: Go core

**Files:**
- Create: `pulsar-go/live.go`, holding:
  - `liveChange`, with `BroadcastOn` and `BroadcastAs` returning `"panel.changed"`;
  - `(*Options).Live(bool)`;
  - `liveConfig(env)`;
  - `markLive(props, channel, keys...)`;
  - `broadcastChange(ctx, key)`;
  - the channel authorizer.
- Modify:
  - `resource.go`: an unexported `static` flag, the `Live(bool)` method, and `ResourceDefinition` gains `isLive() bool`, `liveListeners() []laravel.Listener` and `relatedKey`, as needed;
  - `dashboards.go`: the `Live(bool)` method;
  - `panel.go`: the routes and listeners;
  - `pages.go`, `relations.go` and `share.go`.
- Test: `pulsar-go-demo/tests/feature/panel_live_test.go`

Tests, all with the Reverb env through `laraveltest.Env`:
- `TestIndexPropsAreLive`: `liveProps.rows.listeners[0]` is `{channel:{name:"panel.cars",type:"private"},events:["panel.changed"]}`, and `pagination` is live too.
- `TestDetailRecordAndRelationsAreLive`.
- `TestDashboardMetricsAreLiveOnThePanelChannel`.
- `TestNoLivePropsWithoutReverb` (default env), with `panel.live` null.
- `TestSharedLiveConfig`.
- `TestSavingARecordBroadcastsAChange` (`broadcasttest.New`, `Named("panel.changed")` on `private-panel.cars` and `private-panel`).
- `TestChannelAuthAllowsViewers` and `TestChannelAuthRefusesUsersWithoutViewAny`.
- `TestLiveFalseOnAResourceTurnsItOff`, through a test-only resource or option in the test app.

- [ ] Write the tests and watch them fail. Implement. Run `go test ./...` in `pulsar-go` and `pulsar-go-demo`. Commit.

### Task 3: Rust core

**Files:**
- Create: `pulsar-rust/src/live.rs`. It mirrors the Go names: `live_config`, `mark_live`, `broadcast_change`, the channels and the listeners.
- Modify:
  - `resource.rs`: `const LIVE: bool = true` on `Resource`, and `ErasedResource::live()`;
  - `dashboard.rs`: `.live(bool)`;
  - `lib.rs`: `.live(bool)`, the route and the listeners;
  - `pages.rs` and `share.rs`.
- Test: `pulsar-rust-demo/tests/panel_live.rs`, with the same test names in snake_case and the same assertions.

- [ ] Write the tests and watch them fail. Implement. Run `cargo test` in `pulsar-rust-demo` and `cargo clippy --workspace --all-targets`. Commit.

### Task 4: Conformance

**Files:**
- Modify:
  - `pulsar-go-demo/tests/feature/conformance_test.go`;
  - `pulsar-rust-demo/tests/conformance.rs`;
  - `conformance/conformance.test.ts`, if it compares fields.

Changes:
- Capture `liveProps` as `live_props` (null when absent).
- Boot the conformance apps with the Reverb env, so every page carries live metadata.

- [ ] Change the harnesses, run `node conformance/run.mjs` and expect every scenario to pass. Commit.

### Task 5: UI

**Files:**
- Create: `pulsar-ui/src/live.ts`, holding:
  - `echoOptions(config: PanelLive)`, which returns the Echo constructor options: `broadcaster:'reverb'`, `key`, `wsHost`, `wsPort`, `wssPort`, `forceTLS: scheme==='https'`, `enabledTransports:['ws','wss']`, `authEndpoint`;
  - `liveTransport()`, which returns `echoLive(…, { resolve })`.
- Modify: the app entry (`createInertiaApp({ live: liveTransport() })`) and `package.json` (`laravel-echo`, `pusher-js`, `@inertiajs/core`).
- Test: `pulsar-ui/src/live.test.ts`.
  - `echoOptions` maps http to `forceTLS:false`, and https to `forceTLS:true`.
  - `resolve` throws a clear error when the current page has no `panel.live`.

- [ ] Write the tests and watch them fail. Implement. Run `npm test` and `npm run build`. Commit, and rebuild `dist`.

### Task 6: Demos

- Document the Reverb `.env` values and `reverb:start` in each demo's README. Leave the user's `.env` alone.
- Run the full suites: Go, Rust, UI, conformance and browser flows.
- Commit.
