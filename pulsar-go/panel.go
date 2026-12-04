package panel

import (
	"embed"
	"io/fs"
	"net/http"
	"os"
	"strings"

	laravel "go.laravel.com"
	"go.laravel.com/auth"
	"go.laravel.com/config"
	"go.laravel.com/inertia"
	"go.laravel.com/routing"
	"go.laravel.com/web"
)

const Namespace = "panel"

//go:embed all:dist
var dist embed.FS

//go:embed views
var views embed.FS

type Options struct {
	Path string
	Gate func(r *web.Request) (bool, error)
	User func(r *web.Request) (any, error)
}

type Panel struct {
	options Options
}

func New(configure ...func(*Options)) *Panel {
	options := Options{Path: os.Getenv("ADMIN_PATH")}
	for _, apply := range configure {
		apply(&options)
	}
	options.Path = NormalizePath(options.Path)

	return &Panel{options: options}
}

func NormalizePath(path string) string {
	trimmed := strings.Trim(path, "/")
	if trimmed == "" {
		return "/admin"
	}

	return "/" + trimmed
}

func (p *Panel) Path() string {
	return p.options.Path
}

func (p *Panel) Register(app *laravel.Registrar) error {
	assets, err := fs.Sub(dist, "dist")
	if err != nil {
		return err
	}
	templates, err := fs.Sub(views, "views")
	if err != nil {
		return err
	}
	app.Assets(Namespace, assets)
	app.Views(Namespace, templates)

	app.Web(func(route *routing.Router, cfg *config.Config) {
		admin := route.Prefix(p.options.Path).
			Without(inertia.Middleware{}).
			Middleware(auth.Authenticate{}, gate{allows: p.options.Gate}, panelInertia{})

		admin.Get("/", p.hello).Name("panel.home")
	})

	return nil
}

func (p *Panel) hello(r *web.Request) *web.Response {
	user, err := p.currentUser(r)
	if err != nil {
		return web.Fail(err)
	}

	return p.Render(r, "Panel/Hello", map[string]any{
		"message": "Admin panel is alive",
		"user":    user,
	})
}

func (p *Panel) currentUser(r *web.Request) (any, error) {
	if p.options.User == nil {
		return nil, nil
	}

	return p.options.User(r)
}

type gate struct {
	allows func(r *web.Request) (bool, error)
}

func (g gate) Handle(r *web.Request, next web.Next) *web.Response {
	if g.allows == nil {
		return web.Abort(http.StatusForbidden)
	}
	allowed, err := g.allows(r)
	if err != nil {
		return web.Fail(err)
	}
	if !allowed {
		return web.Abort(http.StatusForbidden)
	}

	return next(r)
}
