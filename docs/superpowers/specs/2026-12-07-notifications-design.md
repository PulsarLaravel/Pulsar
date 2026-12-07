# Notifications

## Why

Nova parity. Nova has a notification centre: app code notifies an admin ("Export ready", "Import failed on row 12",
"Reservation overdue") and it appears in the panel behind a bell, with an unread marker, an optional action link, and
mark-read and delete controls. Pulsar has no way to tell an admin anything outside the page they're looking at.

The user's one hard requirement beyond Nova's shape: **notifications are real time.** A notification sent while an
admin has the panel open lights up the bell within seconds, without a reload, in every install.

## Goals

- App code sends a panel notification through the framework's own notifications, as one more channel next to mail,
  SMS and Slack. Queueing, multi-channel sends and the framework's test fakes work unchanged.
- A ready-made notification for one-off messages, so an app needs no notification type of its own.
- A bell in the header with an unread count, opening a list of the user's notifications.
- Each notification: message, icon, type (`info` | `success` | `warning` | `error`), optional action (label + URL,
  optionally opening in a new tab), sent time, read state.
- Mark one read (opening its action also marks it read), mark all read, delete one, delete all.
- Real time over Reverb when live pages are on; polling when they're off.
- Identical props and endpoints from Go and Rust, checked by conformance.

## Non-goals

- Notifications to anyone but panel users (the panel's user model).
- Rich bodies (markdown, images), grouping, categories, per-user notification preferences.
- Automatic pruning of old notifications. The list shows the newest 50; older rows stay in the table.
- Browser/OS push notifications and sounds.
- Pulsar itself sending notifications for its own events (exports, imports). Apps can do that through the channel; a
  later piece of work may add built-in ones.

## Anti-goals

- **No data over the socket.** The broadcast is a ping; the browser fetches notifications through a normal,
  authorized request. Same rule as live pages.
- **No reading or changing another user's notifications.** Every endpoint is scoped to the signed-in user, on every
  path (panel, MCP, AI panel if they ever expose it).
- **No background traffic when nothing needs it.** Polling runs only when live is off, only while the tab is visible.

## Approaches

1. **A Pulsar channel for the framework's notifications (chosen).** Pulsar registers a `panel` package channel and
   owns a `panel_notifications` table. An app's notification adds a panel message to its channels; Pulsar also ships
   a ready-made notification. Reuses the frameworks' queueing, multi-channel sends and fakes; matches Nova
   (`NovaChannel`, `NovaNotification`).
2. **A standalone call** (`panel.Notify(ctx, user, ...)`) writing the table directly. Simpler to explain, but "email
   and bell" becomes two calls and Pulsar would rebuild queueing and test fakes. Rejected.

Real-time delivery: **Reverb when live is on, polling fallback when it's off** (chosen), rather than Reverb-only, which
would leave Reverb-less installs never real time.

## Design

### Sending

Both languages use their framework's package-channel mechanism (`docs/notifications.md`, "Writing a channel", in
laravel-go v0.2.0 and laravel-rust 0.2.0).

- A **panel message** value with: `Message` (required, plain text), `Icon` (lucide icon name, default `bell`),
  `Type` (`info` default, `success`, `warning`, `error`), `Action` (optional: `Label`, `URL`, `NewTab` bool), and
  `Team` (optional team id, for panels with teams; see Teams below).
- The **channel** stores one row per notifiable, then broadcasts the ping (below). *(Builder's call, approved in the
  design review.)* Like Nova, which needs the `Notifiable` trait on the user model, the app's user model opts in with
  one small method Pulsar defines that returns the user's key as a string (Go: the route method the framework's
  `notification.NewChannel` calls; Rust: the receiver trait the framework's channel macro expects). The guides tell
  apps to add it. Sending a panel message to a notifiable without it is a programming error and fails the way the
  framework fails for any channel route it can't find; it is not silently skipped.
- A **ready-made notification** that carries a panel message and sends only on the panel channel, so
  `user.Notify(panel.Notification{...})` (Go) / `.notify(panel::Notification {...})` (Rust) works with no app type.
- Go: the message, channel and notification live in the `panel` package. Rust: in the `panel` crate, behind no
  feature flag (the crate enables laravel-rust's notifications feature if it needs one).

### Storage

`panel_notifications`: `id` (UUID string), `user_id`, `team_id` (nullable), `type`, `icon`, `message`, `action_label`, `action_url`,
`action_new_tab`, `read_at` (nullable), `created_at`. Index on `(user_id, created_at)`. Shipped as a migration the
app adds to its list, the same way `activity.Migration` works; both demos add it.

### Protocol

Shared props gain:

- `notifications`: `{url, unread, poll_seconds}` for a signed-in user, `null` for guests and when the panel turns notifications off.
  `url` is `{p}/notifications`. `unread` is the user's unread count.

`panel.live` (already shared) gains nothing; the UI subscribes to the user's channel when `live` is set.

JSON endpoints (all behind sign-in and the panel gate, all scoped to the signed-in user, `Accept: application/json`):

| Method | Path | Does | Returns |
| --- | --- | --- | --- |
| GET | `{p}/notifications` | list newest 50 | `{unread, notifications: [notification]}` |
| POST | `{p}/notifications/{id}/read` | mark one read | `{unread}` |
| POST | `{p}/notifications/read` | mark all read | `{unread}` |
| DELETE | `{p}/notifications/{id}` | delete one | `{unread}` |
| DELETE | `{p}/notifications` | delete all | `{unread}` |

`notification`: `{id, message, icon, type, action: {label, url, new_tab} | null, team: {id, label} | null, read: bool,
created_at}` with
`created_at` RFC 3339 UTC `Z`. An `{id}` that isn't the user's answers `404`, never `403`, so ids can't be probed.
Writes take the XSRF header like the other panel JSON writes. Schemas: extend `shared.schema.json`; add
`notifications.schema.json` for the list response; document in `docs/protocol/README.md`.

### Real time

- Channel `private-panel.notifications.{user id}`, authorized at the existing `{p}/broadcasting/auth`: a user may join
  only their own.
- After storing a row, the channel broadcasts `panel.notified` with an empty payload. A failed broadcast is reported
  and never fails the send (same rule as live pages).
- The UI, when `panel.live` is set, subscribes on mount; on a ping it re-fetches `GET {p}/notifications`.
- **Polling covers every case the socket doesn't.** The UI polls `GET {p}/notifications` every **15 seconds** while
  the tab is visible and the socket isn't connected: when `panel.live` is null, and also when it's set but the
  subscription hasn't succeeded or the connection drops (Reverb down, auth refused). It also fetches once on becoming
  visible again and once on reconnecting. The interval is a panel option (Go
  `options.NotificationPolling(time.Duration)`, Rust `.notification_polling(Duration)`), always shared as
  `notifications.poll_seconds`.
- The ping is broadcast **immediately, not queued**, so a missing queue worker doesn't silence it. If a framework can
  only broadcast through the queue, the builder says so in the plan; polling still covers it.
- Turning it off: `options.Notifications(false)` / `.notifications(false)`, which makes `notifications` `null`, hides
  the bell and 404s the endpoints. Default on.

### Teams

*(Decided with the user.)* **One inbox per user, across all teams**, like Nova, which has no teams. The list and the
unread count are the same whichever team (or "All") the user is in. A notification may carry the team it's about.
`team.label` is resolved when the list is read, from the panel's team source; a team the user can no longer reach shows
as `null`. Clicking a notification whose team isn't the current one, while a specific other team is selected, first
switches team through the existing team switch and then follows the action, so the link doesn't land on a scoped 404.
In "All", or with no teams, it just follows the action. The notification shows its team label as small muted text.

### UI

- A bell icon button in the header, between the theme button and the account menu (Nova's spot). `lucide` `Bell`.
  An unread count badge on it when `unread > 0` (`9+` above nine), monochrome per the Laravel Cloud look; `aria-label`
  "Notifications, N unread".
- Clicking opens a **popover** anchored to the bell (not a slide-over), ~360px wide, max ~480px tall, scrolling:
  - Header row: "Notifications", and "Mark all read" and "Clear" text buttons (Clear asks to confirm).
  - Each notification: type-coloured icon (colour for status only: info muted, success green, warning amber, error
    red), message, relative time ("3 min ago", absolute on hover), unread dot, action link, delete (×) on hover/focus.
  - Clicking a notification with an action marks it read and follows the URL (new tab if `new_tab`). Without an action,
    clicking marks it read.
  - Empty state: "No notifications."
- Optimistic updates: mark-read and delete change the list at once and roll back with a toast on failure.
- Works in light and dark.

## Constraints

- Both backends, same props and endpoints; conformance scenarios cover shared props, the list and each write.
- Server-side scoping on every path (AGENTS.md rule).
- Timestamps RFC 3339 UTC `Z`, to the second.
- Feature order per AGENTS.md: spec/plan, protocol, Go, Rust, UI, conformance, docs (both packages + skill if it adds
  a guide).

## Left to the builder

- Exact component split in `pulsar-ui` and how the poller and subscription share one fetch.
- Exact Go and Rust type names, as long as both expose the same concepts and the guides mirror each other.
- Whether "mark all read" and "clear" reach rows past the newest 50 (they should: they mean everything the user has).
- Action URL validation (reject anything but `http(s)` and relative URLs), deterministic ids for conformance, and
  leaving MCP and the AI panel out of this piece of work.
- Demo usage: have both demos send a notification from an existing action (e.g. "Take out of rotation" notifies the
  acting admin) so the feature is exercised end to end.
