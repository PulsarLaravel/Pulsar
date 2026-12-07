# Installing Pulsar in a Laravel Go app

Pulsar serves the admin panel under `/admin` by default. You add it to your app as a package, configure it in
`bootstrap/app.go`, and sign in with an admin account from your own users table.

## Quick start

In a new `laravel new` Go app, this is the whole install:

```go
// go.mod (while Pulsar is unpublished)
require panel.local/panel v0.0.0
replace panel.local/panel => ../pulsar-go
```

```go
// bootstrap/app.go
Packages: []laravel.Package{panel.New()},
```

Run `go mod tidy` and `laravel migrate`, then open `/admin` and sign in with a user from your users table. While
`APP_ENV` is `local`, any signed-in user may enter; set a `Gate` before you deploy (below). The rest of this page
covers the options.

## Add the package

Add the module to `go.mod`. While Pulsar is unpublished, point it at the local checkout:

```go
require panel.local/panel v0.0.0

replace panel.local/panel => ../pulsar-go
```

Then run `go mod tidy`.

## Register it

In `bootstrap/app.go`, list the package in `Packages` and configure it with a function:

```go
import "panel.local/panel"

func Options() laravel.Options {
	return laravel.Options{
		Packages: []laravel.Package{panel.New(configurePanel)},
		// ...
	}
}

func configurePanel(options *panel.Options) {
	options.Name = "Fleet"
	options.Gate = func(r *web.Request) (bool, error) {
		return models.CurrentUser(r.Context()).IsAdmin, nil
	}
	options.User = func(r *web.Request) (any, error) {
		user := models.CurrentUser(r.Context())

		return map[string]any{"id": user.ID, "name": user.Name, "email": user.Email}, nil
	}
}
```

| Option | What it does |
| --- | --- |
| `Name` | The panel's display name, shared as `panel.name`. Defaults to `Admin`. |
| `Gate` | Decides who may enter the panel. Signed-in users it refuses get a `403`. Without a gate, any signed-in user may enter while `APP_ENV` is `local`, and nobody may elsewhere: set one before you deploy. |
| `User` | Describes the signed-in user for the page props. It should return `id`, `name` and `email`. |
| `Share` | Adds props to every panel page. See [Login and shared props](login.md#adding-your-own-props). |
| `Path` | The URL prefix. `ADMIN_PATH` in `.env` sets it, for example `ADMIN_PATH=/backoffice`. |
| `Resources` | The resources the panel manages. See [Resources](resources.md). |
| `Dashboards` | The dashboards, the first one on the home page. See [Dashboards and metrics](dashboards.md). |
| `Teams` | Lists the teams the signed-in user may switch between. See [Roles, permissions and teams](permissions.md#teams). |
| `ActionGate` | Decides whether the current user may run an action, on top of its `Can`. The permission integration sets it. |
| `RenderMarkdown` | Renders Markdown fields on detail pages. The markdown integration sets it. See [Markdown](markdown.md). |
| `UploadDisk` | The disk uploads wait on until a form is saved. Defaults to `local`. See [Media](media.md). |
| `AI` | The assistant's provider: `anthropic.FromEnv(options.Env)`. See [The assistant](ai.md). |
| `Env` | The app's environment, read-only, for integrations that read settings. |
| `MCP` | Serves MCP and the API tokens page: `panel.MCP[models.User]()`. See [MCP](mcp.md). |
| `Tools` | Custom tools agents can call. See [Tools](tools.md). |
| `ToolGate` | Decides whether the current user may use a custom tool. The permission integration sets it. |
| `Spreadsheets` | Reads and writes CSV and Excel files for export and import. The spreadsheet integration sets it. See [Export and import](spreadsheets.md). |
| `ActionRan` | Runs after an action succeeds on a record, inside the action's transaction. An error rolls the action back. The activity integration sets it. See [Activity log](activity.md). |

## Remove your app's own login

The panel brings its own sign-in page at `/admin/login`. If your app has its own `/login` and `/logout` routes,
delete them. Otherwise two login pages will compete for the same users.

## Check it

Start the app and open `/admin`. A guest is sent to `/admin/login`. After signing in as an admin, the panel
renders its dashboard.

## Dark mode

The theme button in the header, next to the account menu, switches between Light, Dark and System. System is the
default and follows the operating system. The choice is saved in the browser, so there is nothing to configure.

## Give your agents the skill

```sh
laravel panel:skills   # or: go run . panel:skills
```

This writes the `building-pulsar-panels` skill to `.agents/skills/` and lists it in `AGENTS.md`. The skill points
agents at the guides for the installed version of Pulsar and gives them the rules for building panels. Run it again
after you upgrade.
