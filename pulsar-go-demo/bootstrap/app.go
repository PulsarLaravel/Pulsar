package bootstrap

import (
	laravel "go.laravel.com"
	"go.laravel.com/auth"
	"go.laravel.com/config"
	"go.laravel.com/db"
	"go.laravel.com/db/sqlite"
	"go.laravel.com/inertia"
	"go.laravel.com/web"
	"panel.local/panel"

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
		Packages: []laravel.Package{panel.New(ConfigurePanel)},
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
		Morphs:     []any{models.Car{}, models.Driver{}},
		Schema:     schema.Dumps,
		Seeders:    seeders.All,

		Commands:  commands.All,
		Schedule:  commands.Schedule,
		Listeners: listeners.All,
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

func ConfigurePanel(options *panel.Options) {
	options.Name = "Fleet Go"
	options.Gate = func(r *web.Request) (bool, error) {
		return models.CurrentUser(r.Context()).IsAdmin, nil
	}
	options.User = func(r *web.Request) (any, error) {
		user := models.CurrentUser(r.Context())

		return map[string]any{"id": user.ID, "name": user.Name, "email": user.Email}, nil
	}
	options.Share = func(*web.Request) (map[string]any, error) {
		return map[string]any{"support_email": "help@fleet.test"}, nil
	}
	options.Resources = []panel.ResourceDefinition{admin.Cars, admin.Companies, admin.Drivers, admin.Locations, admin.Reservations, admin.Unavailabilities}
	options.Dashboards = []panel.Dashboard{admin.Fleet}
}
