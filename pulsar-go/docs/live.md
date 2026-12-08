# Live pages

Panel pages refresh themselves when their data changes. When someone saves, creates or deletes a record, every browser
showing that resource reloads the affected props. It doesn't matter where the write came from: the panel, your own
handlers, a queued job or an agent's tool.

Live pages use [Inertia live props](https://inertiajs.com) over [Reverb](https://reverb.laravel.com). They're on by
default, but only work once broadcasting goes to Reverb. Without Reverb, the panel works exactly as before, and you don't
need a Reverb server to run it.

## Turning it on

Point broadcasting at Reverb in `.env`:

```ini
BROADCAST_CONNECTION=reverb
REVERB_APP_ID=my-app
REVERB_APP_KEY=my-key
REVERB_APP_SECRET=my-secret
REVERB_HOST=localhost
REVERB_PORT=8080
REVERB_SCHEME=http
```

Live pages stay off while `BROADCAST_CONNECTION` isn't `reverb` or `REVERB_APP_KEY` is empty.

Then run `laravel reverb:start` next to your app and a queue worker. In production, add a Reverb resource on Laravel
Cloud. The panel sends the browser `REVERB_APP_KEY`, `REVERB_HOST`, `REVERB_PORT` and `REVERB_SCHEME`, and never the
secret.

## What refreshes

| Page | Props | Channel |
| --- | --- | --- |
| Resource list and lenses | `rows`, `pagination` | `private-panel.{resource}` |
| Detail page | `record` | `private-panel.{resource}` |
| Detail page | each relation card | `private-panel.{related resource}` |
| Dashboard | `metrics` | `private-panel` |

Forms aren't live, so nobody loses what they're typing.

For each resource, the panel listens to its model's `Created`, `Updated` and `Deleted` events.

- After each write it broadcasts `panel.changed` with an empty payload to the resource's channel and to the panel channel.
- Browsers then reload the props through the normal, authorized request, so no record data travels over the socket.
- A failed broadcast is reported and never fails the write.
- Bulk query writes don't fire model events, so they don't refresh pages.

The panel authorizes its channels at `POST {panel path}/broadcasting/auth`, behind sign-in and the panel's gate. A user
may join `panel.{resource}` only if the resource's `ViewAny` policy allows them. Your app's own channel routes are
untouched.

## Turning it off

For the whole panel, from code:

```go
panel.New(func(options *panel.Options) {
	options.Live(false)
})
```

Or from the environment, without a deploy, for example when the app uses Reverb but you don't want the panel to:

```ini
ADMIN_LIVE=false
```

For one resource or one dashboard:

```go
var Cars = panel.Resource[models.Car, models.User]{
	Key: "cars",
	// ...
}.Live(false)

panel.Dashboard{Key: "fleet", Label: "Fleet", Metrics: metrics}.Live(false)
```

A resource that isn't live broadcasts nothing, so its relation cards on other resources' pages stop refreshing too.

Notifications use a private channel of their own, `private-panel.notifications.{id}`, to ping the bell. See [Notifications](notifications.md).
