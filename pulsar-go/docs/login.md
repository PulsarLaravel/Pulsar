# Panel login and shared props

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

- `panel`: `{ name, path, tokens_url, ai_url, live }`. `name` comes from the `Name` option.
- `auth`: `{ user }`. `user` is `null` for guests, and otherwise what the `User` option returns.
- `navigation`: the dashboards and resources the admin may open. It is empty for guests.
- `team`: the current team and the teams to switch between, or `null` without `Teams`.

## Adding your own props

Set `Share` to add props to every panel page. The panel adds its own `panel`, `auth`, `navigation` and `team` keys on top,
and Pulsar's keys win if your map uses the same names.

```go
options.Share = func(*web.Request) (map[string]any, error) {
	return map[string]any{"support_email": "help@fleet.test"}, nil
}
```
