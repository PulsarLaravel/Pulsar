# Notifications Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Panel users get real-time notifications behind a header bell, sent through each framework's notifications as a `panel` channel, identical in Go and Rust.

**Architecture:** Each backend registers a `panel` notification channel that writes `panel_notifications` and pings `private-panel.notifications.{user id}` with `panel.notified` (broadcast immediately). Shared props carry `notifications: {url, unread, poll_seconds}`; JSON endpoints under `{p}/notifications` list and change the signed-in user's rows only. The UI bell subscribes over Echo when live is on and polls whenever the socket isn't connected.

**Tech Stack:** Go (`go.laravel.com` v0.2.0: `notification`, `broadcast`, `schema`), Rust (`laravel-rust` 0.2.0: `#[notification::channel]`, `Receives<C>`, `broadcast::private(..).send_now`), React + Radix popover + laravel-echo, JSON Schema 2020, Playwright-free conformance runner.

**Spec:** `docs/superpowers/specs/2026-12-07-notifications-design.md`

## Global Constraints

- Table `panel_notifications`: `id` (UUID string, primary), `user_id` string indexed, `team_id` string nullable, `type`, `icon`, `message`, `action_label` nullable, `action_url` nullable, `action_new_tab` bool default false, `read_at` nullable timestamp, `created_at` timestamp; index `(user_id, created_at)`.
- Types: `info` (default) | `success` | `warning` | `error`. Icon default `bell`.
- Shared prop `notifications`: `{url: "{p}/notifications", unread: int, poll_seconds: int}` for a signed-in user; `null` for guests or when off. Default `poll_seconds` 15.
- Endpoints (signed in + gate, user-scoped, JSON): `GET {p}/notifications` → `{unread, notifications}` newest 50; `POST {p}/notifications/{id}/read`, `POST {p}/notifications/read`, `DELETE {p}/notifications/{id}`, `DELETE {p}/notifications` → `{unread}`. Unknown or foreign id → `404`. Mark-all/clear affect all the user's rows.
- `notification` JSON: `{id, message, icon, type, action: {label, url, new_tab} | null, team: {id, label} | null, read, created_at}`, `created_at` `YYYY-MM-DDTHH:MM:SSZ`.
- Channel `private-panel.notifications.{user id}`, event `panel.notified`, empty payload, sent **immediately** (Go `broadcast.SendNow`, Rust `.send_now`), errors reported never returned.
- Action URL must be relative (`/…`) or `http(s)://`; anything else fails the message's validation (Go `Validate() error`, Rust channel `check`).
- Options: Go `options.Notifications(on bool)`, `options.NotificationPolling(d time.Duration)`; Rust `.notifications(on: bool)`, `.notification_polling(d: Duration)`. Off → prop `null`, endpoints 404, bell hidden.
- Laravel Cloud look; works in light and dark; colour only for the four types.

## Rulings made while planning

- **Migration self-registers** like `panel_tokens` (Go `app.Migrations(..., notificationMigration)` in `panel.go:145`; Rust a new file in `pulsar-rust/database/migrations/` picked up by `token_migrations`), not activity-style app opt-in. The spec said "the same way `activity.Migration` works", but notifications are core, like tokens, and the panel already self-registers its core tables. Cost if wrong: apps can't defer the table; trivial to change.
- **Go has no `user.Notify`**: sending is `notification.Send(ctx, n, &user)`. Docs show that.
- **Conformance ids**: runners normalise UUID-shaped strings to `00000000-0000-0000-0000-000000000000`, like they normalise timestamps, so Go and Rust lists compare.

## Review Focus

- A user hits another user's notification id on read/delete: `404`, row untouched. → Tasks 3 and 6 tests.
- Notifications switched off: prop `null` **and** every endpoint `404`, channel auth refused. → Tasks 3 and 6 tests.
- Socket configured but never connects (Reverb down): bell still updates by polling. → Task 8 test.
- `javascript:` action URL: rejected at send, never stored. → Tasks 2 and 5 tests.
- Bulk action on 2 records sends 2 notifications and unread becomes 2 (counts are per row, not per send). → Tasks 4 and 7 tests.

---

### Task 1: protocol

**Files:**
- Modify: `docs/protocol/shared.schema.json` (add `notifications` to `required`, as `oneOf [null, {title: PanelNotifications, url, unread, poll_seconds}]`)
- Create: `docs/protocol/notifications.schema.json` (`$id …/v0/notifications.schema.json`; `$defs`: `PanelNotification` per Global Constraints; root = list response `{unread, notifications: PanelNotification[]}`)
- Modify: every `docs/protocol/examples/*.json` (add `"notifications": {"url": "/admin/notifications", "unread": 0, "poll_seconds": 15}`, `null` in `Panel-Login.json`)
- Modify: `docs/protocol/README.md` (shared props bullet; endpoints table; channel + event)
- Modify: `pulsar-ui/scripts/protocol-types.mjs` (add `notifications.schema.json` root + `PanelNotification` to emitted types), regenerate `pulsar-ui/src/protocol.ts`
- Test: `pulsar-ui/src/protocol.test.ts`

- [ ] **Step 1:** Add test `the notifications list schema accepts a list and rejects a bad type` — compile `notifications.schema.json` with the existing Ajv instance; a sample with one `success` notification (action set, team null) is valid; `type: "loud"` is invalid; `created_at: "2026-12-07 10:00:00"` is invalid.
- [ ] **Step 2:** `cd pulsar-ui && npx vitest run src/protocol.test.ts` — FAIL (schema missing).
- [ ] **Step 3:** Write the schemas, examples, README; `npm run protocol:types`.
- [ ] **Step 4:** `npx vitest run src/protocol.test.ts && npm run types:check` — PASS (types check may need `notifications` in UI test fixtures that build shared props by hand; add `notifications: null` there).
- [ ] **Step 5:** Commit `feat(protocol): notifications shared prop, list schema and endpoints`.

### Task 2: Go — channel, message, storage

**Files:**
- Create: `pulsar-go/notifications.go`
- Modify: `pulsar-go/panel.go` (register channel via `app.NotificationChannels(NotificationChannel)`; migrations list `:145`; options fields)
- Test: `pulsar-go-demo/tests/feature/panel_notifications_test.go`

**Interfaces:**
- Produces:
  - `type NotificationReceiver interface { PanelNotificationID() string }`
  - `type Message struct { Text string; Icon string; Type string; Action *NotificationAction; Team string }` with `Validate() error`
  - `type NotificationAction struct { Label, URL string; NewTab bool }`
  - `var NotificationChannel = notification.NewChannel("panel", NotificationReceiver.PanelNotificationID, sendNotification)`
  - `type Notification struct { Message }` whose `Messages(NotificationReceiver) (notification.Messages, error)` returns only the panel message.
  - `func (options *Options) Notifications(on bool)`, `func (options *Options) NotificationPolling(d time.Duration)`
  - internal: `sendNotification(ctx, userID string, m Message) error` inserts the row (UUID id, defaults applied, `created_at` now UTC) then `broadcast.SendNow(ctx, broadcast.Private("panel.notifications."+userID), "panel.notified", map[string]any{})`, reporting a broadcast error with `laravel.Report`.

- [ ] **Step 1: Failing tests** (demo user gets `PanelNotificationID()` in Task 4; for now the test file defines its own receiver only if the demo user lacks it — prefer doing Task 4's one-line `PanelNotificationID` on `models.User` here and committing it with this task):
  - `TestSendingAPanelNotificationStoresItForTheUser` — `notification.Send(ctx, panel.Notification{Message: panel.Message{Text: "Export ready", Type: "success", Action: &panel.NotificationAction{Label: "Download", URL: "/admin/exports/1"}}}, &admin)`; one row with `user_id = admin id`, `type success`, `icon bell`, `read_at NULL`.
  - `TestSendingPingsTheUsersChannelImmediately` — with `broadcasttest.New`, assert one `panel.notified` on `private-panel.notifications.<admin id>` sent now (not queued).
  - `TestAJavascriptActionURLIsRejected` — `URL: "javascript:alert(1)"` → `notification.Send` returns an error; zero rows.
  - `TestAnUnknownTypeIsRejected` — `Type: "loud"` → error.
- [ ] **Step 2:** `cd pulsar-go-demo && go test ./tests/feature -run Notification` — FAIL.
- [ ] **Step 3:** Implement. Migration name `2026_12_07_100000_create_panel_notifications_table`.
- [ ] **Step 4:** Same command PASS; then `go test ./...` in `pulsar-go` and `pulsar-go-demo`.
- [ ] **Step 5:** Commit `feat(pulsar-go): a panel notification channel stores and pings`.

### Task 3: Go — endpoints, shared prop, channel auth

**Files:**
- Modify: `pulsar-go/notifications.go` (handlers), `pulsar-go/panel.go` (routes after `/search`, only when on), `pulsar-go/share.go` (prop), `pulsar-go/live.go` (`channels.PrivateRequest("panel.notifications.{user}", …)` allowing only `r.PathValue("user") == auth.ID(ctx)` and only when on)
- Test: `pulsar-go-demo/tests/feature/panel_notifications_test.go`

**Interfaces:**
- Consumes: `sendNotification`, options from Task 2. Team labels via `p.teamLabels(r)` / `teamLabel` (`tokens.go:139/155`); timestamps via `timestampLayout`.
- Produces: handlers `listNotifications`, `readNotification`, `readAllNotifications`, `deleteNotification`, `clearNotifications` returning `web.JSON`.

- [ ] **Step 1: Failing tests:**
  - `TestTheNotificationsPropCountsUnread` — send 2, read 1 via endpoint; `/admin` prop `notifications` = `{url: "/admin/notifications", unread: 1, poll_seconds: 15}`.
  - `TestTheListIsNewestFirstAndCapsAtFifty` — 51 sent; GET returns 50, first is newest, `unread` 51.
  - `TestAnotherUsersNotificationIs404` — coordinator's id; admin POST read and DELETE → 404; row unchanged.
  - `TestMarkAllAndClearReachEveryRow` — 51 rows; POST `/notifications/read` → `{unread: 0}`; DELETE `/notifications` → 0 rows for admin, coordinator's rows intact.
  - `TestTheTeamLabelIsResolvedAtReadTime` — message `Team: <acme id>`; list item `team: {id, label: "Acme …"}`; a team the user can't reach → `team: null`.
  - `TestNotificationsOffHidesEverything` — panel with `Notifications(false)`: prop `null`, GET 404, channel auth for own channel refused.
  - `TestOnlyTheOwnerMayJoinTheirChannel` — `/admin/broadcasting/auth` own channel 200, another user's 403.
  - `TestPollingIntervalIsConfigurable` — `NotificationPolling(30*time.Second)` → `poll_seconds: 30`.
- [ ] **Step 2:** `go test ./tests/feature -run Notification` — FAIL.
- [ ] **Step 3:** Implement. 404 by scoping every query with `WhereEq("user_id", auth.ID(ctx))` and aborting on 0 affected rows, like `revokeToken`.
- [ ] **Step 4:** PASS; full `go test ./...` in both Go modules.
- [ ] **Step 5:** Commit `feat(pulsar-go): notification endpoints, shared prop and channel`.

### Task 4: Go demo — send one for real

**Files:**
- Modify: `pulsar-go-demo/models/user.go` (`PanelNotificationID()` if not done in Task 2), `pulsar-go-demo/admin/vehicles.go:146` (`takeOutOfRotation` sends `panel.Notification` to the acting user: Text `"<plate> is out of rotation"`, Type `warning`, Icon `wrench`, Action `{Label: "View", URL: "/admin/resources/vehicles/<id>"}`, Team = vehicle's company id)
- Test: `pulsar-go-demo/tests/feature/panel_actions_test.go`

- [ ] **Step 1:** Extend `TestTakeOutOfRotationCreatesUnavailabilities`: after the 2-vehicle run, admin's `notifications.unread` is 2 and the list's first message ends with "is out of rotation".
- [ ] **Step 2:** FAIL. **Step 3:** implement (the `_ *models.User` parameter becomes `user`). **Step 4:** PASS + full suite.
- [ ] **Step 5:** Commit `feat(pulsar-go-demo): taking a vehicle out of rotation notifies the admin`.

### Task 5: Rust — channel, message, storage

**Files:**
- Create: `pulsar-rust/src/notifications.rs`, `pulsar-rust/database/migrations/2026_12_07_000001_create_panel_notifications_table.rs`
- Modify: `pulsar-rust/src/lib.rs` (module, re-exports, builder fields `notifications: bool` default true, `notification_polling: Duration` default 15s, env none)
- Test: `pulsar-rust-demo/tests/panel_notifications.rs`

**Interfaces (mirror Task 2):**
- `#[derive(Clone, Copy)] pub struct PanelChannel;` with `#[notification::channel(name = "panel")] impl PanelChannel { async fn send(route: String, message: Message) -> laravel::Result<()>; fn check(message: &Message) -> laravel::Result<()> }`
- `pub struct Message { pub text: String, pub icon: Option<String>, pub kind: Kind, pub action: Option<NotificationAction>, pub team: Option<String> }` (`Kind` enum `Info|Success|Warning|Error`, serde lowercase; field named `kind` because `type` is reserved — JSON stays `type`)
- `pub struct NotificationAction { pub label: String, pub url: String, pub new_tab: bool }`
- `pub struct Notification(pub Message);` with `#[notification] impl` and `#[via(PanelChannel)]` returning the message; generic over the receiver if the macro requires a concrete type, otherwise over any `Receives<PanelChannel>`.
- Users opt in: `impl Receives<PanelChannel> for User { fn route(&self) -> Option<String> { Some(self.id.to_string()) } }` (demo, Task 7 — do it here with the tests).
- Ping: `broadcast::private(format!("panel.notifications.{route}")).send_now("panel.notified", json!({}))`, `laravel::report` on error.

- [ ] **Step 1: Failing tests** mirroring Task 2: `sending_a_panel_notification_stores_it_for_the_user`, `sending_pings_the_users_channel_immediately`, `a_javascript_action_url_is_rejected`. (An unknown type can't be expressed in Rust; skip that one — the enum is the check.)
- [ ] **Step 2:** `cd pulsar-rust-demo && cargo test --test panel_notifications` — FAIL (compile).
- [ ] **Step 3:** Implement. Timestamps via `.format("%Y-%m-%dT%H:%M:%SZ")` like `tokens.rs:90`.
- [ ] **Step 4:** PASS; `cargo test` in `pulsar-rust` and `pulsar-rust-demo`.
- [ ] **Step 5:** Commit `feat(pulsar-rust): a panel notification channel stores and pings`.

### Task 6: Rust — endpoints, shared prop, channel auth

**Files:** `pulsar-rust/src/notifications.rs` (handlers), `lib.rs` routes after `/search` (`:531`) when on, `share.rs` prop (`:61` area), `live.rs` channel `panel.notifications.{user}` authorizing `user == auth id`, team labels via `tokens::team_labels` (make it `pub(crate)`).

- [ ] **Step 1:** Failing tests mirroring every Task 3 test (snake_case names).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS + full suites. **Step 5:** Commit `feat(pulsar-rust): notification endpoints, shared prop and channel`.

### Task 7: Rust demo — send one for real

Mirror Task 4 in `pulsar-rust-demo/src/admin/vehicles.rs:216` and `tests/panel_actions.rs:234` (`_user` becomes `user`). Commit `feat(pulsar-rust-demo): taking a vehicle out of rotation notifies the admin`.

### Task 8: UI — bell, list, real time

**Files:**
- Create: `pulsar-ui/src/lib/notifications.ts`, `pulsar-ui/src/components/NotificationBell.tsx`
- Modify: `pulsar-ui/src/live.ts` (export `subscribePrivate(channel: string, event: string, onEvent: () => void, onState: (connected: boolean) => void): () => void` using `resolveEcho().private(name).listen('.' + event, …)`, `subscribed`/`error` channel callbacks and the pusher connection `state_change`), `pulsar-ui/src/layouts/PanelLayout.tsx` (bell between `ThemeMenu` and `UserMenu` when `notifications` is not null)
- Test: `pulsar-ui/src/lib/notifications.test.ts`, `pulsar-ui/src/components/NotificationBell.test.tsx`

**Interfaces:**
- `useNotifications(config: PanelNotifications, live: PanelLive | null, userId: string)` → `{ unread: number; items: PanelNotification[] | null; refresh(): Promise<void>; markRead(id): void; markAllRead(): void; remove(id): void; clear(): void }`. Polls every `poll_seconds` while `document.visibilityState === 'visible'` and not connected; refreshes on `visibilitychange` to visible and on reconnect; subscribes when `live` is set. Writes are optimistic, roll back and `toast.error` on failure; send `X-XSRF-TOKEN` (move `xsrfToken` from `live.ts` to an export and reuse it).

- [ ] **Step 1: Failing tests** (fake timers, `fetch` stub, live module mocked):
  - `polls when live is off` — advance 15s → second GET.
  - `polls while the socket is down and stops once connected` — live set, `onState(false)` → polls; `onState(true)` → no further polls.
  - `a ping refreshes the list` — call the captured `onEvent` → GET.
  - `does not poll a hidden tab` — `visibilityState = 'hidden'`, advance 30s → no GET.
  - Bell: `shows the unread count` (`aria-label` "Notifications, 3 unread", badge `3`; `12` → `9+`); `opens the newest first`; `clicking a notification marks it read and follows its action` (`router.visit` for relative, `window.open` for `new_tab`); `switches team first when the notification is for another team` (current team `2`, item team `1` → `router.post('/admin/team', {team: '1'}, {onSuccess → visit})`); `mark all read and clear` (clear confirms); `delete rolls back on failure` (DELETE 500 → item back, toast).
- [ ] **Step 2:** `npx vitest run src/lib/notifications.test.ts src/components/NotificationBell.test.tsx` — FAIL.
- [ ] **Step 3:** Implement. Popover `w-[360px]`, list `max-h-[480px] overflow-y-auto`, rows dense (`px-3 py-2 text-[13px]`), type icon colours: info `text-muted-foreground`, success `text-emerald-600 dark:text-emerald-400`, warning `text-amber-600 dark:text-amber-400`, error `text-red-600 dark:text-red-400`; relative time with absolute in `title`; unread dot `bg-foreground`; delete `×` visible on hover/focus. Empty: "No notifications.".
- [ ] **Step 4:** `npx vitest run && npm run types:check && npm run build` — PASS.
- [ ] **Step 5:** Look at it in both themes on the running Go demo (take a vehicle out of rotation, watch the bell). Commit `feat(pulsar-ui): a notification bell that updates in real time`.

### Task 9: conformance

**Files:** `conformance/scenarios.json`; the UUID normaliser in `pulsar-go-demo/tests/feature/conformance_test.go` (next to `normalizeTimestamps`) and `pulsar-rust-demo/tests/conformance.rs` (same place).

- [ ] **Step 1:** Add scenarios (both languages): `notifications-list-empty` (GET as admin), `notifications-list-after-action` (`before`: POST the take-out-of-rotation action on vehicle 1), `notifications-read-all`, `notifications-clear`, `notifications-read-unknown-404` (POST `/admin/notifications/00000000-0000-0000-0000-000000000000/read`), `notifications-guest` (GET as guest → redirect).
- [ ] **Step 2:** `node conformance/run.mjs` — FAIL on id mismatch before the normaliser.
- [ ] **Step 3:** Add normalisers. **Step 4:** `node conformance/run.mjs` PASS (all existing scenarios too: every page's shared props now carry `notifications`).
- [ ] **Step 5:** Commit `test(conformance): notifications`.

### Task 10: docs

**Files:** create `pulsar-go/docs/notifications.md` and `pulsar-rust/docs/notifications.md` (sending, the receiver method, the ready-made notification, real time and polling, turning off, teams); one line in both `live.md` (the notifications channel); add a row to both `skills/building-pulsar-panels/SKILL.md` tables (`Notifications, the bell, real time | notifications.md`).

- [ ] **Step 1:** Write them, mirrored.
- [ ] **Step 2:** Commit `docs: notifications`.
