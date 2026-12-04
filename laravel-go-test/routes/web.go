package routes

import (
	"net/http"

	"go.laravel.com/auth"
	"go.laravel.com/config"
	"go.laravel.com/routing"
	"go.laravel.com/web"

	"app/handlers/sessions"
	"app/handlers/welcome"
)

func Web(route *routing.Router, cfg *config.Config) {
	route.Get("/", welcome.Show)

	route.Get("/login", sessions.Create).Name("login").Middleware(auth.RedirectIfAuthenticated{})
	route.Post("/login", sessions.Store).Middleware(auth.RedirectIfAuthenticated{})
	route.Post("/logout", sessions.Destroy).Name("logout").Middleware(auth.Authenticate{})

	route.Fallback(func(*web.Request) *web.Response {
		return web.Abort(http.StatusNotFound)
	})
}
