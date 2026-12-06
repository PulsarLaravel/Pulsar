# Roles, permissions and teams

The `panel.local/panel/permission` package connects the panel to
[laravel-permission](https://github.com/spatie/laravel-permission-go). It's optional: a panel without it works as before.

With it installed:

- Every resource gets four permissions: `view cars`, `create cars`, `update cars` and `delete cars`.
- Every action gets one more: `run check-in on reservations`.
- Roles and Permissions resources appear in the panel.
- Actions are allowed only with their `run …` permission.
- A user's roles can be edited with a checklist field.

## Install

Register laravel-permission with teams turned on, and pass it the panel's resolver. Then install the integration
after your resources, tools and `Gate` are set. It wraps the gate, and without one nobody may enter:

```go
import (
	spatie "github.com/spatie/laravel-permission-go"
	"panel.local/panel"
	"panel.local/panel/permission"
)

var Permissions = permission.Config{
	Roles: []permission.Role{
		{Name: "super-admin"},
		{Name: "fleet-manager", Permissions: append(
			permission.Names(admin.Cars, admin.Drivers),
			"view roles", "view users", "update users",
		)},
	},
}

func Packages() []laravel.Package {
	return []laravel.Package{
		spatie.New(permission.Spatie(Permissions), func(config *spatie.Config) { config.Teams = true }),
		panel.New(configurePanel),
	}
}

func configurePanel(options *panel.Options) {
	options.Resources = []panel.ResourceDefinition{admin.Cars, admin.Drivers, admin.Users}
	options.Teams = admin.Teams
	options.Gate = func(r *web.Request) (bool, error) {
		return panel.TeamID(r.Context()) != "", nil
	}
	if err := permission.Install[models.User](options, Permissions); err != nil {
		panic(err)
	}
}
```

`Install` checks the config and returns an error for:

- an unknown mode
- a role without a name
- two roles with the same name
- a role that grants a permission which is neither generated nor listed in `Permissions`

`*` grants a role everything.

On the first panel request, the integration creates every generated and declared permission and every code role,
then syncs those roles' grants. It never deletes anything. Call `permission.Sync(ctx, config, resources...)` from a
seeder to do the same ahead of time.

## Config

| Field | What it does |
| --- | --- |
| `Mode` | `permission.Hybrid` (the default), `permission.Code` or `permission.UI`. See below. |
| `Roles` | Roles declared in code, each with its permission names. |
| `Permissions` | Extra permission names your own code checks, such as `export cars`. |
| `SuperAdmin` | The role that is granted everything. Defaults to `super-admin`. |
| `SystemTeam` | The team where the super-admin role counts. Defaults to `"0"`. |
| `Guard` | The guard roles and permissions belong to. Defaults to `web`. |

### Modes

- **Hybrid:** code roles and generated permissions are locked in the panel and show as "Managed in: code". Admins
  can add their own roles and permissions next to them.
- **Code:** nothing can be created, changed or deleted in the panel. Roles and Permissions are read-only.
- **UI:** only permissions are created from code. `Roles` is ignored, and every role is made and edited in the panel.

## Policies

Check permissions in your policies with `permission.Allow` (or `permission.Can` for a `bool`):

```go
Policy: panel.Policy[models.Car, models.User]{
	ViewAny: func(ctx context.Context, user *models.User) error {
		return permission.Allow(ctx, user, "view cars")
	},
},
```

For a resource that needs nothing more, `permission.Policy[models.Car, models.User]("cars")` fills all five
abilities with the generated permissions.

Permissions decide what a user may do. The resource's `Scope` still decides which records they see, so keep tenant
limits there.

## Teams

`Options.Teams` lists the teams the signed-in user may work in:

```go
func Teams(r *web.Request) ([]panel.Team, error)
```

- The panel keeps the chosen team in the session (`panel.team`).
- It falls back to the first team when the chosen one is no longer offered.
- It shares the team as the `team` prop, and the sidebar shows a switcher when there are two or more.
- `panel.TeamID(ctx)` returns the current team in scopes, policies and metrics.
- laravel-permission resolves its team from it, so roles are checked in that team.
- Outside a request, set a team with `panel.WithTeam(ctx, team)`.

Roles and permissions shared by every team can only be changed from the system team. In a company team, the
shared roles are listed but read-only, roles the company creates belong to that company, and permissions can't be
created, changed or deleted.

A super-admin holds their role in `SystemTeam`, and is granted everything whichever team they're in. The same role
held in a company team grants nothing.

## Assigning roles

Add the roles field to your users resource:

```go
permission.RolesField[models.User, models.User](Permissions)
```

It offers the roles visible in the current team. In the system team, those are the global roles. In a company
team, they are the global roles plus that team's own, without the super-admin role. Saving syncs the user's roles in
the current team.

Admins can't hand out more than they hold. Assigning a role, or ticking a permission on a role, that carries a
permission the editor lacks fails validation with "You can't grant permissions you don't have." The super-admin is
exempt.

## Fields used by the integration

Three field types the integration needs are available to any resource:

- `panel.Checklist[M](label, attribute, options, load, save)` is a group of checkboxes stored outside the record's
  columns. Give options a `Group` to group them.
- `panel.Computed[M](field, read)` shows a value worked out from the record. It is never written.
- `panel.ComputedContext[M](field, func(ctx, record M) (any, error))` does the same when working it out needs the database, such as a related record. It runs once per record on each page that shows the field, so hide it from the list when it queries.

A resource's `Defaults` hook fills values on create, after validation, for columns the form doesn't show.
