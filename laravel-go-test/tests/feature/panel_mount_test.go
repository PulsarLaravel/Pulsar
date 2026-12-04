package feature_test

import (
	"encoding/json"
	"net/http"
	"net/url"
	"testing"

	"go.laravel.com/laraveltest"
	"panel.local/panel"

	"app/database/factories"
	"app/tests"
)

type inertiaPage struct {
	Component string         `json:"component"`
	Props     map[string]any `json:"props"`
	URL       string         `json:"url"`
	Version   string         `json:"version"`
}

func TestGuestRedirectedToLogin(t *testing.T) {
	tests.New(t).Get("/admin").AssertRedirectToRoute("login")
}

func TestNonAdminForbidden(t *testing.T) {
	client := tests.New(t)
	executive := client.Create(factories.Executive)

	client.ActingAs(&executive).Get("/admin").AssertForbidden()
}

func TestAdminSeesHelloPage(t *testing.T) {
	client := tests.New(t)
	admin := client.Create(factories.Admin)

	client.ActingAs(&admin).Get("/admin").
		AssertOK().
		AssertSee("/vendor/panel/").
		AssertSee("Panel/Hello")
}

func TestInertiaJSONAndVersionConflict(t *testing.T) {
	client := tests.New(t)
	admin := client.Create(factories.Admin)
	signedIn := client.ActingAs(&admin)

	var page inertiaPage
	body := signedIn.WithHeader("X-Inertia", "true").WithHeader("X-Inertia-Version", panel.AssetVersion()).
		Get("/admin").
		AssertOK().
		AssertHeader("X-Inertia", "true").
		Body
	if err := json.Unmarshal([]byte(body), &page); err != nil {
		t.Fatalf("Inertia visit body is not a page object: %v\n%s", err, body)
	}
	if page.Component != "Panel/Hello" || page.Props["message"] != "Admin panel is alive" {
		t.Fatalf("page = %+v, want Panel/Hello saying Admin panel is alive", page)
	}

	signedIn.WithHeader("X-Inertia", "true").WithHeader("X-Inertia-Version", "stale").
		Get("/admin").
		AssertStatus(http.StatusConflict).
		AssertHeaderPresent("X-Inertia-Location")
}

func TestAdminLogsInAndReachesThePanel(t *testing.T) {
	client := tests.New(t)
	admin := client.Create(factories.Admin)

	client.Get("/admin").AssertRedirectToRoute("login")
	client.Post("/login", url.Values{"email": {admin.Email}, "password": {"password"}}).AssertRedirect("/admin")
	client.Get("/admin").AssertOK().AssertSee("Panel/Hello")
}

func TestAdminPathFromEnvironmentMovesThePanel(t *testing.T) {
	client := tests.New(t, laraveltest.Env(map[string]string{"ADMIN_PATH": "backoffice/"}))
	admin := client.Create(factories.Admin)

	client.ActingAs(&admin).Get("/backoffice").AssertOK().AssertSee("Panel/Hello")
	client.ActingAs(&admin).Get("/admin").AssertNotFound()
}
