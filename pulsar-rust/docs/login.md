# Panel login

The panel signs admins in on its own page, at `{path}/login` (`/admin/login` by default).

## Behaviour

- **Guests** who visit a panel page are redirected to `{path}/login`. The page they wanted is remembered.
- **Signing in** uses your app's session guard. After a successful sign-in, the admin returns to the page they
  wanted, if that page is inside the panel. Any other address is ignored and the admin lands on `{path}`.
- **Failed attempts** show `These credentials do not match our records.` under the email field.
- **Throttling**: five failed attempts per minute, per email address and IP address. Further attempts show
  `Too many login attempts. Please try again in N seconds.` A successful sign-in clears the count.
- **Signed-in visitors** who open the login page are redirected to `{path}`.
- **Signed-in users who fail the gate** get a `403`.
- **Logging out** (`POST {path}/logout`) ends the session and redirects to `{path}/login`.

## Shared props

Every panel page receives these props, and none of your app's shared props:

- `panel`: `{ name, path, tokens_url, ai_url, live }`. `name` comes from `.name(...)`, and defaults to `Admin`.
  `tokens_url`, `ai_url` and `live` are `null` unless MCP, the assistant or [live pages](live.md) are on.
- `auth`: `{ user }`. `user` is `null` for guests, and otherwise what `.user(...)` returns.
- `navigation`: the dashboards and resources the admin may open. It is empty for guests.
- `team`: the current team and the teams on offer, or `null` without [teams](permissions.md#teams).

## Adding your own props

Use `.share(...)` to add props to every panel page. Return a map from the closure, and the panel adds its own
`panel`, `auth`, `navigation` and `team` keys on top. Pulsar's keys win if your map uses the same names.

```rust
panel::PanelServiceProvider::new()
    .replacing_inertia::<HandleInertiaRequests>()
    .share(|_request| {
        Box::pin(async {
            let mut shared = serde_json::Map::new();
            shared.insert("support_email".to_owned(), serde_json::json!("help@fleet.test"));
            Ok(shared)
        })
    })
```
