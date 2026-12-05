package feature_test

import (
	"strconv"
	"testing"

	spatie "github.com/spatie/laravel-permission-go"
	"go.laravel.com/laraveltest"

	"app/models"
	"app/tests"
)

func systemManager(t *testing.T) (*laraveltest.Client, models.User) {
	t.Helper()
	client := tests.New(t).Seed("fleet")
	ctx := spatie.WithTeam(client.Context(), "0")
	coordinator := fleetUser(t, ctx, "coordinator@acme.test")
	if err := spatie.AssignRole(ctx, &coordinator, spatie.Name("fleet-manager")); err != nil {
		t.Fatal(err)
	}
	client.ActingAs(&coordinator).PostJSON("/admin/team", map[string]any{"team": "0"})

	return client, coordinator
}

func holdsSuperAdmin(t *testing.T, client *laraveltest.Client, user models.User) bool {
	t.Helper()
	held, err := spatie.HasRole(spatie.WithTeam(client.Context(), "0"), &user, spatie.Name("super-admin"))
	if err != nil {
		t.Fatal(err)
	}

	return held
}

func TestAManagerCantMakeThemselvesSuperAdmin(t *testing.T) {
	client, coordinator := systemManager(t)
	path := "/admin/resources/users/" + strconv.FormatInt(coordinator.ID, 10)

	body := client.ActingAs(&coordinator).PutJSON(path, map[string]any{"roles": []string{"fleet-manager", "super-admin"}}).AssertUnprocessable().Body

	assertEscalation(t, body)
	if holdsSuperAdmin(t, client, coordinator) {
		t.Fatal("the coordinator became a super-admin")
	}
}

func TestAManagerCantDemoteASuperAdmin(t *testing.T) {
	client, coordinator := systemManager(t)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	path := "/admin/resources/users/" + strconv.FormatInt(admin.ID, 10)

	body := client.ActingAs(&coordinator).PutJSON(path, map[string]any{"roles": []string{}}).AssertUnprocessable().Body

	assertEscalation(t, body)
	if !holdsSuperAdmin(t, client, admin) {
		t.Fatal("the super-admin was demoted")
	}
}

func TestASuperAdminCanGrantSuperAdmin(t *testing.T) {
	client, coordinator := systemManager(t)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	path := "/admin/resources/users/" + strconv.FormatInt(coordinator.ID, 10)

	client.ActingAs(&admin).PutJSON(path, map[string]any{"roles": []string{"fleet-manager", "super-admin"}}).AssertRedirect(path)

	if !holdsSuperAdmin(t, client, coordinator) {
		t.Fatal("the grant didn't happen")
	}
}
