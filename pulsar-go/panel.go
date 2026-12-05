package panel

import (
	"embed"
	"io/fs"
	"net/http"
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
	Path      string
	Name      string
	Gate      func(r *web.Request) (bool, error)
	User      func(r *web.Request) (any, error)
	Share     func(r *web.Request) (map[string]any, error)
	Resources []ResourceDefinition
}

type Panel struct {
	configure []func(*Options)
	options   Options
	registry  map[string]ResourceDefinition
}

func New(configure ...func(*Options)) *Panel {
	return &Panel{configure: configure}
}

func NormalizePath(path string) string {
	trimmed := strings.Trim(path, "/")
	if trimmed == "" {
		return "/admin"
	}

	return "/" + trimmed
}

func (p *Panel) Register(app *laravel.Registrar) error {
	p.options = Options{Path: app.Env().String("ADMIN_PATH", "/admin"), Name: "Admin"}
	for _, change := range p.configure {
		change(&p.options)
	}
	p.options.Path = NormalizePath(p.options.Path)
	if err := validateResources(p.options.Resources); err != nil {
		return err
	}
	p.registry = make(map[string]ResourceDefinition, len(p.options.Resources))
	for _, definition := range p.options.Resources {
		p.registry[definition.ResourceKey()] = definition
	}
	app.Services(p)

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
	app.Commands(&SkillsCommand{})

	app.Web(func(route *routing.Router, cfg *config.Config) {
		pages := route.Prefix(p.options.Path).
			Without(inertia.Middleware{}).
			Middleware(panelInertia{share: p.share})

		guest := pages.Middleware(redirectIfSignedIn{home: p.options.Path})
		guest.Get("/login", p.loginPage).Name("panel.login")
		guest.Post("/login", p.login)

		signedIn := pages.Middleware(authenticate{loginPath: p.options.Path + "/login"})
		signedIn.Post("/logout", p.logout).Name("panel.logout")

		admin := signedIn.Middleware(gate{allows: p.options.Gate})
		admin.Get("/", p.dashboard).Name("panel.home")
		admin.Get("/resources/{key}", p.index).Name("panel.index")
		admin.Get("/resources/{key}/new", p.createForm).Name("panel.create")
		admin.Post("/resources/{key}", p.store).Name("panel.store")
		admin.Get("/resources/{key}/{id}", p.show).Name("panel.show")
		admin.Get("/resources/{key}/{id}/{page}", p.recordPage).Name("panel.edit")
		admin.Put("/resources/{key}/{id}", p.update).Name("panel.update")
		admin.Delete("/resources/{key}/{id}", p.destroy).Name("panel.destroy")
		admin.Post("/resources/{key}/actions/{action}", p.runAction)
	})

	return nil
}

func (p *Panel) dashboard(r *web.Request) *web.Response {
	return p.Render(r, "Panel/Dashboard", map[string]any{"dashboard": nil, "dashboards": []any{}, "metrics": []any{}})
}

func signedIn(r *web.Request) bool {
	return auth.Check(r.Context())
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
