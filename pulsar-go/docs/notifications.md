# Notifications

The panel has a bell in its header. Notifications you send to a user show up there, with an unread count, and the user can
read, delete or clear them. They're stored in the database, so they survive a reload and a deploy.

## Install

The `panel_notifications` table ships with the package. Plain `laravel migrate` creates it, so there's nothing to register.

> **Run `laravel migrate` before you load the panel after upgrading.** An app that already runs Pulsar gets the table
> from this migration. Until it runs, every signed-in panel page fails with `no such table: panel_notifications`.

## Opting a user in

A user receives notifications when the user type has a `PanelNotificationID` method. Return the id the panel knows the signed-in user by:

```go
func (user User) PanelNotificationID() string {
	return strconv.FormatInt(user.ID, 10)
}
```

The id must match what the signed-in user has, because the bell reads the rows stored under it.

## Sending

`panel.Notify` stores a notification for the user and pings their browser:

```go
err := panel.Notify(ctx, &user, panel.Message{
	Text:   "Your export is ready",
	Type:   "success",
	Icon:   "download",
	Action: &panel.NotificationAction{Label: "Download", URL: "/exports/42", NewTab: true},
})
```

The message is checked before it's stored. A message with no text, an unknown type, an action with no label or an action URL that isn't allowed makes the send fail with an error, and nothing is stored.

## The message

| Field | Meaning |
| --- | --- |
| `Text` | What the notification says. Required. |
| `Icon` | The name of a Lucide icon. Defaults to `bell`. |
| `Type` | `info` (the default), `success`, `warning` or `error`. It sets the icon's colour. |
| `Action` | An optional link: a label, a URL, and whether it opens in a new tab. |
| `Team` | The id of the team the notification is about. See Teams. |

An action URL is either a path on your site that starts with a single `/`, or an `http://` or `https://` address. Protocol-relative
URLs such as `//example.com`, `javascript:` links, backslashes and control characters are rejected.

## Composing the panel channel

To send a notification through your own notification class alongside other channels, route it through the panel channel
and put a `panel.Message` in its channels:

```go
type ExportReady struct{ Name string }

func (n ExportReady) Messages(panel.NotificationReceiver) (notification.Messages, error) {
	return notification.Messages{Channels: []any{
		panel.Message{Text: n.Name + " is ready", Type: "success"},
		// other channels' messages here
	}}, nil
}
```

For a notification that only goes to the bell, `panel.Notification{Message: msg}` is ready made. `panel.Notify` sends it for you.

## Real time

When [live pages](live.md) are on and Reverb is running, sending a notification pings the user's private channel,
`private-panel.notifications.{id}`, with an empty `panel.notified` event. The browser then refetches the list over the normal
authorized request, so the notification text never travels over the socket. A user may only join their own channel.
A failed ping is reported and never fails the send.

Without Reverb the bell still works by polling. Every N seconds, the browser fetches the list, but only while the tab is visible and
the socket isn't connected. The interval is 15 seconds by default and can't go below 1:

```go
panel.New(func(options *panel.Options) {
	options.NotificationPolling(30 * time.Second)
})
```

## The list

The bell shows the 50 newest notifications. Each has its icon, text, time and action. Opening a notification marks it as read and follows its action.
Users can also mark all as read, delete one, or clear them all. Every request reads and writes only the signed-in user's own rows.

## Teams

A user has one inbox across all teams: the list and the unread count are the same whichever team is selected. A message may carry the id of the team it's about, and
the bell shows that team's name as small muted text next to it. A team the user can no longer reach shows no label.

Clicking a notification while another specific team is selected switches to the notification's team first, then follows the action, so the link doesn't land on a page scoped to the wrong team. With "All teams" selected, or in a panel without teams, it just follows the action.

```go
panel.Message{Text: "Van 12 is out of rotation", Team: strconv.FormatInt(location.CompanyID, 10)}
```

## Turning it off

```go
panel.New(func(options *panel.Options) {
	options.Notifications(false)
})
```

With notifications off, the shared `notifications` prop is `null`, so the bell disappears. The notification routes and the user's channel are gone as well. Notifications already stored stay in the table.
