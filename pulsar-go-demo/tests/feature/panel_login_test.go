package feature_test

import (
	"net/url"
	"strings"
	"testing"

	"go.laravel.com/laraveltest"
	"go.laravel.com/webtest"

	"app/database/factories"
	"app/tests"
)

const credentialsError = "These credentials do not match our records."

func assertComponent(t *testing.T, response *webtest.Response, component string) {
	t.Helper()
	if !strings.Contains(response.Body, `"component":"`+component+`"`) {
		t.Fatalf("response is not the %s page:\n%.400s", component, response.Body)
	}
}

func signIn(client *laraveltest.Client, email, password string) *webtest.Response {
	return client.From("/admin/login").Post("/admin/login", url.Values{"email": {email}, "password": {password}})
}

func TestGuestRedirectedToPanelLogin(t *testing.T) {
	tests.New(t).Get("/admin?from=vehicles").AssertRedirect("/admin/login")
}

func TestLoginPageRendersWithSharedProps(t *testing.T) {
	response := tests.New(t).Get("/admin/login").AssertOK()

	assertComponent(t, response, "Panel/Login")
	response.
		AssertProp("panel", map[string]any{"name": "Fleet Go", "path": "/admin", "tokens_url": "/admin/tokens", "ai_url": nil, "live": nil}).
		AssertProp("auth.user", nil).
		AssertProp("navigation", []any{})
}

func TestAdminSignsInAndReturnsToIntendedPage(t *testing.T) {
	client := tests.New(t)
	admin := client.Create(factories.Admin)

	client.Get("/admin?from=vehicles").AssertRedirect("/admin/login")
	signIn(client, admin.Email, "password").AssertRedirect("/admin?from=vehicles").AssertAuthenticatedAs(&admin)
}

func TestIntendedURLOutsidePanelIgnored(t *testing.T) {
	client := tests.New(t)
	admin := client.Create(factories.Admin)

	client.WithSession(map[string]any{"url.intended": "/somewhere-else"})
	signIn(client, admin.Email, "password").AssertRedirect("/admin")
}

func TestWrongPasswordShowsCredentialsError(t *testing.T) {
	client := tests.New(t)
	admin := client.Create(factories.Admin)

	signIn(client, admin.Email, "wrong").
		AssertRedirect("/admin/login").
		AssertGuest().
		AssertProp("errors.email", credentialsError)
}

func TestFailedLoginsAreThrottled(t *testing.T) {
	client := tests.New(t)
	admin := client.Create(factories.Admin)

	for range 5 {
		signIn(client, admin.Email, "wrong")
	}
	message := signIn(client, strings.ToUpper(admin.Email), "password").AssertGuest().Prop[string]("errors.email")
	if !strings.HasPrefix(message, "Too many login attempts. Please try again in ") {
		t.Fatalf("errors.email = %q, want the throttle message", message)
	}
}

func TestSignedInVisitorSkipsLoginPage(t *testing.T) {
	client := tests.New(t)
	admin := client.Create(factories.Admin)

	client.ActingAs(&admin).Get("/admin/login").AssertRedirect("/admin")
}

func TestNonAdminSignsInAndGetsForbidden(t *testing.T) {
	client := tests.New(t)
	executive := client.Create(factories.Executive)

	signIn(client, executive.Email, "password").AssertRedirect("/admin")
	client.Get("/admin").AssertForbidden()
}

func TestLogoutEndsSession(t *testing.T) {
	client := tests.New(t)
	admin := client.Create(factories.Admin)

	signIn(client, admin.Email, "password")
	client.Post("/admin/logout", url.Values{}).AssertRedirect("/admin/login").AssertGuest()
	client.Get("/admin").AssertRedirect("/admin/login")
}

func TestAppSharedPropsDoNotLeakIntoPanel(t *testing.T) {
	tests.New(t).Get("/admin/login").AssertOK().AssertPropMissing("name").AssertPropMissing("status")
}

func TestShareHookAddsProps(t *testing.T) {
	tests.New(t).Get("/admin/login").AssertOK().AssertProp("support_email", "help@fleet.test")
}

func TestDemoLoginPageIsGone(t *testing.T) {
	tests.New(t).Get("/login").AssertNotFound()
}

func TestPanelHomeIsTheDashboard(t *testing.T) {
	client := tests.New(t)
	admin := client.Create(factories.Admin)

	response := client.ActingAs(&admin).Get("/admin").AssertOK()
	assertComponent(t, response, "Panel/Dashboard")
	response.AssertProp("auth.user.email", admin.Email).AssertProp("auth.user.name", admin.Name)
}

func TestIntendedURLOnAnotherHostIgnored(t *testing.T) {
	client := tests.New(t)
	admin := client.Create(factories.Admin)

	client.WithSession(map[string]any{"url.intended": "//evil.test/admin/resources/vehicles"})
	signIn(client, admin.Email, "password").AssertRedirect("/admin")
}

func TestThePageShellAppliesTheStoredThemeBeforePaint(t *testing.T) {
	response := tests.New(t).Get("/admin/login").AssertOK()

	head, _, _ := strings.Cut(response.Body, "</head>")
	if !strings.Contains(head, "localStorage.getItem('pulsar:theme')") {
		t.Fatalf("the <head> doesn't read the stored theme:\n%s", head)
	}
}
