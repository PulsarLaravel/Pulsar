package panel

import (
	"errors"
	"net/http"
	"net/url"
	"strings"

	"go.laravel.com/auth"
	"go.laravel.com/rate"
	"go.laravel.com/validation"
	"go.laravel.com/validation/rule"
	"go.laravel.com/web"
)

const intendedKey = "url.intended"

type credentials struct {
	Email    string `json:"email" transform:"lowercase"`
	Password string `json:"password"`
	Remember bool   `json:"remember"`
}

func (c *credentials) Rules() validation.Rules {
	return validation.For(c,
		rule.Field(&c.Email, rule.Required, rule.Email),
		rule.Field(&c.Password, rule.Required),
	)
}

func (p *Panel) loginPage(r *web.Request) *web.Response {
	return p.Render(r, "Panel/Login", nil)
}

func (p *Panel) login(r *web.Request) *web.Response {
	form, err := r.Validate[credentials]()
	if err != nil {
		return web.Fail(err)
	}

	limit := rate.PerMinute(5)
	key := "panel-login:" + strings.ToLower(form.Email) + "|" + r.IP()
	if _, err := rate.Check(r, key, limit); err != nil {
		if tooMany, ok := errors.AsType[*rate.TooManyAttemptsError](err); ok {
			return web.Fail(tooMany.On("email", "Too many login attempts. Please try again in :seconds seconds."))
		}

		return web.Fail(err)
	}

	if err := auth.Attempt(r, form.Email, form.Password, form.Remember); err != nil {
		return p.failedLogin(r, key, limit, err)
	}
	if err := rate.Clear(r, key); err != nil {
		return web.Fail(err)
	}

	return web.Redirect(p.intendedURL(r))
}

func (p *Panel) failedLogin(r *web.Request, key string, limit rate.Limit, err error) *web.Response {
	if _, invalid := errors.AsType[*web.InputError](err); !invalid {
		return web.Fail(err)
	}
	if hitErr := rate.Hit(r, key, limit); hitErr != nil {
		return web.Fail(hitErr)
	}

	return web.Fail(err)
}

func (p *Panel) intendedURL(r *web.Request) string {
	intended, _ := r.Session().Pull[string](intendedKey)
	target, err := url.Parse(intended)
	if err != nil || intended == "" {
		return p.options.Path
	}
	if target.Host != "" && target.Host != r.Host {
		return p.options.Path
	}
	if target.Path != p.options.Path && !strings.HasPrefix(target.Path, p.options.Path+"/") {
		return p.options.Path
	}

	return target.RequestURI()
}

func (p *Panel) logout(r *web.Request) *web.Response {
	if err := auth.Logout(r); err != nil {
		return web.Fail(err)
	}

	return web.Redirect(p.options.Path + "/login")
}

type authenticate struct {
	loginPath string
}

func (a authenticate) Handle(r *web.Request, next web.Next) *web.Response {
	if signedIn(r) {
		return next(r)
	}
	if r.Method == http.MethodGet {
		r.Session().Put(intendedKey, r.FullURL())
	}

	return web.Redirect(a.loginPath)
}

type redirectIfSignedIn struct {
	home string
}

func (g redirectIfSignedIn) Handle(r *web.Request, next web.Next) *web.Response {
	if signedIn(r) {
		return web.Redirect(g.home)
	}

	return next(r)
}
