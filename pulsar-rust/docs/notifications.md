# Notifications

The panel has a bell in its header. Notifications you send to a user show up there, with an unread count, and the user can
read, delete or clear them. They're stored in the database, so they survive a reload and a deploy.

## Install

The `panel_notifications` table ships with the package. Plain `laravel migrate` creates it, so there's nothing to register.

> **Run `laravel migrate` before you load the panel after upgrading.** An app that already runs Pulsar gets the table
> from this migration. Until it runs, every signed-in panel page fails with `no such table: panel_notifications`.

## Opting a user in

A user receives notifications when the user type implements `Receives<PanelChannel>`. `route` returns the id the panel knows the signed-in user by:

```rust
use laravel::notification::Receives;
use panel::PanelChannel;

impl Receives<PanelChannel> for User {
    fn route(&self) -> Option<String> {
        Some(self.id.to_string())
    }
}
```

The id must match what the signed-in user has, because the bell reads the rows stored under it.

## Sending

`panel::notify` stores a notification for the user and pings their browser:

```rust
use panel::{Kind, Message, NotificationAction};

panel::notify(
    &user,
    Message {
        text: "Your export is ready".into(),
        kind: Kind::Success,
        icon: Some("download".into()),
        action: Some(NotificationAction {
            label: "Download".into(),
            url: "/exports/42".into(),
            new_tab: true,
        }),
        ..Default::default()
    },
)
.await?;
```

The message is checked before it's stored. A message with no text, an action with no label or an action URL that isn't allowed makes the send fail with an error, and nothing is stored.

## The message

| Field | Meaning |
| --- | --- |
| `text` | What the notification says. Required. |
| `icon` | The name of a Lucide icon. Defaults to `bell`. |
| `kind` | `Kind::Info` (the default), `Kind::Success`, `Kind::Warning` or `Kind::Error`. It sets the icon's colour. |
| `action` | An optional link: a label, a URL, and whether it opens in a new tab. |
| `team` | The id of the team the notification is about. See Teams. |

An action URL is either a path on your site that starts with a single `/`, or an `http://` or `https://` address. Protocol-relative
URLs such as `//example.com`, `javascript:` links, backslashes and control characters are rejected.

## Composing the panel channel

To send a notification through your own notification class alongside other channels, route it through the panel channel
with `#[via(PanelChannel)]`:

```rust
pub struct ExportReady(String);

#[laravel::notification]
impl<N: Receives<PanelChannel>> ExportReady {
    #[via(PanelChannel)]
    fn panel(&self, _user: &N) -> Message {
        Message {
            text: format!("{} is ready", self.0),
            kind: Kind::Success,
            ..Default::default()
        }
    }
}
```

For a notification that only goes to the bell, `panel::Notification(message)` is ready made. `panel::notify` sends it for you.

## Real time

When [live pages](live.md) are on and Reverb is running, sending a notification pings the user's private channel,
`private-panel.notifications.{id}`, with an empty `panel.notified` event. The browser then refetches the list over the normal
authorized request, so the notification text never travels over the socket. A user may only join their own channel.
A failed ping is reported and never fails the send.

Without Reverb the bell still works by polling. Every N seconds, the browser fetches the list, but only while the tab is visible and
the socket isn't connected. The interval is 15 seconds by default and can't go below 1:

```rust
use std::time::Duration;

panel::PanelServiceProvider::new().notification_polling(Duration::from_secs(30))
```

## The list

The bell shows the 50 newest notifications. Each has its icon, text, time and action. Opening a notification marks it as read and follows its action.
Users can also mark all as read, delete one, or clear them all. Every request reads and writes only the signed-in user's own rows.

## Teams

A user has one inbox across all teams: the list and the unread count are the same whichever team is selected. A message may carry the id of the team it's about, and
the bell shows that team's name as small muted text next to it. A team the user can no longer reach shows no label.

Clicking a notification while another specific team is selected switches to the notification's team first, then follows the action, so the link doesn't land on a page scoped to the wrong team. With "All teams" selected, or in a panel without teams, it just follows the action.

```rust
Message {
    text: "Van 12 is out of rotation".into(),
    team: Some(location.company_id.to_string()),
    ..Default::default()
}
```

## Turning it off

```rust
panel::PanelServiceProvider::new().notifications(false)
```

With notifications off, the shared `notifications` prop is `null`, so the bell disappears. The notification routes and the user's channel are gone as well. Notifications already stored stay in the table.
