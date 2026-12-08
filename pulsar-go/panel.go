package panel

import (
	"context"
	"embed"
	"io/fs"
	"net/http"
	"strings"
	"time"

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
	Path       string
	Name       string
	Gate       func(r *web.Request) (bool, error)
	User       func(r *web.Request) (any, error)
	Share      func(r *web.Request) (map[string]any, error)
	Resources  []ResourceDefinition
	Dashboards []Dashboard
	Teams      func(r *web.Request) ([]Team, error)
	ActionGate func(ctx context.Context, resource, action string) (bool, error)
	ActionRan  func(ctx context.Context, resource, action string, id any) error

	RenderMarkdown func(ctx context.Context, source string) (string, error)
	UploadDisk     string
	Spreadsheets   *Spreadsheets
	MCP            *MCPConfig
	Tools          []ToolDefinition
	AI             AIProvider
	Env            *config.Env
	ToolGate       func(ctx context.Context, name string) (bool, error)

	noNotifications     bool
	notificationPolling time.Duration

	static bool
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
	p.options = Options{Path: app.Env().String("ADMIN_PATH", "/admin"), Name: "Admin", Env: app.Env(), notificationPolling: defaultPollInterval}
	for _, change := range p.configure {
		change(&p.options)
	}
	p.options.Path = NormalizePath(p.options.Path)
	if err := validateResources(p.options.Resources); err != nil {
		return err
	}
	if err := ValidateDashboards(p.options.Dashboards); err != nil {
		return err
	}
	if err := validateTools(p.options.Resources, p.options.Tools); err != nil {
		return err
	}
	p.registry = make(map[string]ResourceDefinition, len(p.options.Resources))
	for _, definition := range p.options.Resources {
		p.registry[definition.ResourceKey()] = definition
	}
	app.Services(p)
	app.Listeners(p.liveListeners()...)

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
			Middleware(panelInertia{panel: p})

		guest := pages.Middleware(redirectIfSignedIn{home: p.options.Path})
		guest.Get("/login", p.loginPage).Name("panel.login")
		guest.Post("/login", p.login)

		signedIn := pages.Middleware(authenticate{loginPath: p.options.Path + "/login"})
		signedIn.Post("/logout", p.logout).Name("panel.logout")

		admin := signedIn.Middleware(gate{allows: p.options.Gate})
		admin.Post("/broadcasting/auth", p.liveChannels().Authorize)
		admin.Get("/", p.dashboard).Name("panel.home")
		admin.Get("/dashboards/{key}", p.dashboard)
		admin.Get("/resources/{key}", p.index).Name("panel.index")
		admin.Get("/resources/{key}/new", p.createForm).Name("panel.create")
		admin.Post("/resources/{key}", p.store).Name("panel.store")
		admin.Get("/resources/{key}/{id}", p.show).Name("panel.show")
		admin.Get("/resources/{key}/{id}/{page}", p.recordPage).Name("panel.edit")
		admin.Put("/resources/{key}/{id}", p.update).Name("panel.update")
		admin.Delete("/resources/{key}/{id}", p.destroy).Name("panel.destroy")
		admin.Post("/resources/{key}/actions/{action}", p.runAction)
		admin.Post("/resources/{key}/import", p.importSheet)
		admin.Post("/uploads/{key}/{field}", p.upload)
		admin.Post("/uploads/{key}/actions/{action}/{field}", p.actionUpload)
		admin.Get("/resources/{key}/{id}/media/{media}", p.media)
		admin.Get("/resources/{key}/{id}/media/{media}/{conversion}", p.media)
		admin.Post("/team", p.switchTeam)
		admin.Get("/search", p.globalSearch)
		if p.notificationsOn() {
			admin.Get("/notifications", p.listNotifications)
			admin.Post("/notifications/read", p.readAllNotifications)
			admin.Delete("/notifications", p.clearNotifications)
			admin.Post("/notifications/{id}/read", p.readNotification)
			admin.Delete("/notifications/{id}", p.deleteNotification)
		}
		if p.options.AI != nil {
			admin.Get("/ai/conversation", p.aiConversation)
			admin.Post("/ai/messages", p.aiSend)
			admin.Post("/ai/conversations/{id}/confirm", p.aiConfirm)
		}
		if p.options.MCP != nil {
			admin.Get("/tokens", p.tokensPage)
			admin.Post("/tokens", p.createToken)
			admin.Delete("/tokens/{id}", p.revokeToken)
		}
	})
	app.Migrations(aiMigration, tokenMigration, notificationMigration)
	app.NotificationChannels(NotificationChannel)
	if p.options.MCP != nil {
		app.Bare(func(route *routing.Router, cfg *config.Config) {
			endpoint := route.Prefix(p.options.Path)
			endpoint.Get("/mcp", methodNotAllowed)
			endpoint.Delete("/mcp", methodNotAllowed)
			endpoint.Middleware(bearerToken{}, p.options.MCP.authenticate(), mcpContext{panel: p}, gate{allows: p.options.Gate}).Post("/mcp", p.mcp)
		})
	}

	return nil
}

func (p *Panel) dashboard(r *web.Request) *web.Response {
	links := make([]map[string]any, 0, len(p.options.Dashboards))
	for _, dashboard := range p.options.Dashboards {
		links = append(links, map[string]any{"key": dashboard.Key, "label": dashboard.Label, "href": p.options.Path + "/dashboards/" + dashboard.Key})
	}
	props := map[string]any{"dashboard": nil, "dashboards": links, "metrics": []any{}}

	shown, found := p.chosenDashboard(r.PathValue("key"))
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	if shown == nil {
		return p.Render(r, "Panel/Dashboard", props)
	}
	metrics, err := shown.metrics(r.Context(), r.URL.Query())
	if err != nil {
		return web.Fail(err)
	}
	props["dashboard"] = map[string]any{"key": shown.Key, "label": shown.Label}
	props["metrics"] = metrics
	if p.liveOn() && !shown.static {
		markLive(props, liveChannel, "metrics")
	}

	return p.Render(r, "Panel/Dashboard", props)
}

func (p *Panel) chosenDashboard(key string) (*Dashboard, bool) {
	if key == "" && len(p.options.Dashboards) == 0 {
		return nil, true
	}
	if key == "" {
		return &p.options.Dashboards[0], true
	}
	for index := range p.options.Dashboards {
		if p.options.Dashboards[index].Key == key {
			return &p.options.Dashboards[index], true
		}
	}

	return nil, false
}

func signedIn(r *web.Request) bool {
	return auth.Check(r.Context())
}

type gate struct {
	allows func(r *web.Request) (bool, error)
}

func (g gate) Handle(r *web.Request, next web.Next) *web.Response {
	if g.allows == nil && config.From(r).App.Env == config.Local {
		return next(r)
	}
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
