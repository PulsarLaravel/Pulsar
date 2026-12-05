package feature_test

import (
	"testing"

	"go.laravel.com/laraveltest"

	"panel.local/panel"

	"app/bootstrap"
	"app/tests"
)

func clientWithoutGate(t *testing.T, environment string) *laraveltest.Client {
	t.Helper()
	options := bootstrap.Options()
	options.Packages = bootstrap.Packages(func(options *panel.Options) {
		options.Gate = nil
	})

	return tests.NewWith(t, options, laraveltest.Env(map[string]string{"APP_ENV": environment})).Seed("fleet")
}

func TestWithoutAGateSignedInUsersEnterLocally(t *testing.T) {
	client := clientWithoutGate(t, "local")
	user := fleetUser(t, client.Context(), "robert@acme.test")

	client.ActingAs(&user).Get("/admin").AssertOK()
}

func TestWithoutAGateOtherEnvironmentsRefuseEveryone(t *testing.T) {
	client := clientWithoutGate(t, "testing")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).Get("/admin").AssertForbidden()
}
