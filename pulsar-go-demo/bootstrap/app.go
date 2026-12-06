package bootstrap

import (
	"slices"

	activitylog "github.com/spatie/laravel-activitylog-go"
	medialibrary "github.com/spatie/laravel-medialibrary-go"
	spatie "github.com/spatie/laravel-permission-go"
	spatietags "github.com/spatie/laravel-tags-go"
	spatietranslatable "github.com/spatie/laravel-translatable-go"
	laravel "go.laravel.com"
	"go.laravel.com/auth"
	"go.laravel.com/config"
	"go.laravel.com/db"
	"go.laravel.com/db/sqlite"
	"go.laravel.com/inertia"
	"go.laravel.com/web"
	"panel.local/panel"
	"panel.local/panel/activity"
	"panel.local/panel/anthropic"
	"panel.local/panel/markdown"
	"panel.local/panel/media"
	"panel.local/panel/permission"
	"panel.local/panel/spreadsheet"

	"app/admin"
	"app/commands"
	"app/database/migrations"
	"app/database/schema"
	"app/database/seeders"
	"app/jobs"
	"app/listeners"
	"app/models"
	"app/resources"
	"app/routes"
	"app/services"
)

func Options() laravel.Options {
	return laravel.Options{
		Packages: Packages(),
		Routes: laravel.Routes{
			Web:      routes.Web,
			API:      routes.API,
			Channels: routes.Channels,
			Health:   "/up",
		},
		Middleware: func(m *laravel.Middleware, cfg *config.Config) {
			m.Proxies = []string{"127.0.0.1/32", "::1/128"}
			m.Web.Append(auth.Session[models.User]{})

			m.Web.Append(inertia.Middleware{
				Share:     share,
				ErrorPage: "Error",
			})
		},
		Views: resources.Views,

		Drivers:    []db.Driver{sqlite.Driver},
		Migrations: migrations.All,
		Morphs:     []any{models.Vehicle{}, models.Driver{}},
		Schema:     schema.Dumps,
		Seeders:    seeders.All,

		Commands:  commands.All,
		Schedule:  commands.Schedule,
		Listeners: slices.Concat(listeners.All, admin.ActivityListeners(), admin.MediaListeners()),
		Jobs:      jobs.All,

		Services: laravel.BuildServices(services.New),
	}
}

func share(r *web.Request) (inertia.Props, error) {
	return inertia.Props{
		"name":   config.From(r).App.Name,
		"status": r.Session().Get("status"),
	}, nil
}

func Packages(change ...func(*panel.Options)) []laravel.Package {
	return []laravel.Package{
		spatie.New(permission.Spatie(admin.Permissions), func(config *spatie.Config) { config.Teams = true }),
		activitylog.New(activity.Spatie[models.User]()),
		spatietags.New(),
		medialibrary.New(media.Configure("company", "vehicle", "reservation")),
		spatietranslatable.New(func(config *spatietranslatable.Config) { config.FallbackAny = true }),
		panel.New(slices.Concat([]func(*panel.Options){ConfigurePanel, Integrate}, change)...),
	}
}

func ConfigurePanel(options *panel.Options) {
	options.Name = "Fleet Go"
	options.Gate = func(r *web.Request) (bool, error) {
		return panel.TeamID(r.Context()) != "", nil
	}
	options.User = func(r *web.Request) (any, error) {
		user := models.CurrentUser(r.Context())

		return map[string]any{"id": user.ID, "name": user.Name, "email": user.Email}, nil
	}
	options.Share = func(*web.Request) (map[string]any, error) {
		return map[string]any{"support_email": "help@fleet.test"}, nil
	}
	options.Teams = admin.Teams
	options.Resources = admin.Resources()
	options.Dashboards = []panel.Dashboard{admin.Fleet}
	options.Tools = admin.Tools()
	options.MCP = panel.MCP[models.User]()
	options.AI = anthropic.FromEnv(options.Env)
}

func Integrate(options *panel.Options) {
	if err := markdown.Install(options); err != nil {
		panic(err)
	}
	if err := activity.Install(options, admin.Activity); err != nil {
		panic(err)
	}
	if err := permission.Install[models.User](options, admin.Permissions); err != nil {
		panic(err)
	}
	options.Spreadsheets = spreadsheet.New()
}
