# Activity log

The `panel.local/panel/activity` package connects the panel to
[laravel-activitylog](https://github.com/spatie/laravel-activitylog-go). It's optional: a panel without it works as
before.

With it installed:

- Every create, update and delete made through the panel is logged with the signed-in admin as the causer and
  `source: "ui"` in its properties (`mcp` or `ai`, plus the tool's name, when an agent made the change). Only the
  fields the resource declares are logged, never passwords or remember tokens, and only the ones that changed.
  An update that changes none of them isn't logged.
- Every action logs one `run` entry per record it ran on, with the action's key in its properties.
- An Activity resource lists the log, newest first. It's read-only, filters by event and causer, and shows a
  readable summary of each change, such as `Mileage: 8250 → 99001`.
- A record's detail page can show its own activity as a card.
- Admins see only activity on records their resources' `Scope` lets them see.

Writes that fail validation or authorization, and actions whose transaction rolls back, leave no activity.

## Install

Register laravel-activitylog with the panel's settings, and observe the models you want logged. Then install the
integration after your resources are listed, and before the permission integration if you use it:

```go
import (
	activitylog "github.com/spatie/laravel-activitylog-go"
	"panel.local/panel/activity"
)

var Activity = activity.Config[models.User]{
	Users: "users",
	Allow: func(ctx context.Context, user *models.User) error {
		return permission.Allow(ctx, user, "view activity")
	},
}

func Packages() []laravel.Package {
	return []laravel.Package{
		activitylog.New(activity.Spatie[models.User]()),
		panel.New(configurePanel),
	}
}

func Listeners() []laravel.Listener {
	return slices.Concat(
		activity.Observe(admin.Cars),
		activity.Observe(admin.Drivers),
	)
}

func integrate(options *panel.Options) {
	if err := activity.Install(options, Activity); err != nil {
		panic(err)
	}
}
```

- `Users` names the resource that lists your users. The Causer column links to it.
- `Allow` decides who may open the Activity resource. Leave it out to let every admin in.
- The log shows activity for the resources already in `options.Resources` when `Install` runs. An entry about any
  other model is hidden.

Add `activity.Migration` to your migrations after laravel-activitylog's own. It creates the `panel_activity` view
the resource reads from.

Seeders should run inside `activitylog.WithoutLogging(ctx)`, or seeding fills the log.

## Activity on a detail page

Add `activity.Field()` to a resource's fields to show that record's activity as a card:

```go
func carFields() []panel.Field {
	return []panel.Field{
		panel.Text("Make", "make"),
		activity.Field(),
	}
}
```

The card loads after the page, like any other relation.

## Permissions

With the permission integration, the Activity resource brings a `view activity` permission. Grant it to the roles
that should read the log. There are no create, update or delete permissions to grant: nobody can change the log
through the panel. To create `view activity` from a seeder, pass the resource to `permission.Sync` as well:
`activity.Resource(Activity, resources...)` builds it outside the panel.
