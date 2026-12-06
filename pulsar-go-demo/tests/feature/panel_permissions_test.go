package feature_test

import (
	"context"
	"fmt"
	"slices"
	"strings"
	"testing"

	spatie "github.com/spatie/laravel-permission-go"
	"go.laravel.com/db"
	"go.laravel.com/laraveltest"

	"panel.local/panel"
	"panel.local/panel/activity"
	"panel.local/panel/permission"

	"app/admin"
	"app/models"
	"app/tests"
)

func teamOptionsOf(t *testing.T, page inertiaPage) []string {
	t.Helper()
	team, ok := page.Props["team"].(map[string]any)
	if !ok {
		t.Fatalf("team = %v, want an object", page.Props["team"])
	}
	labels := []string{}
	for _, option := range team["options"].([]any) {
		labels = append(labels, option.(map[string]any)["label"].(string))
	}

	return labels
}

func navigationKeysOf(page inertiaPage) []string {
	keys := []string{}
	for _, item := range page.Props["navigation"].([]any) {
		keys = append(keys, item.(map[string]any)["key"].(string))
	}

	return keys
}

func roleIDOf(t *testing.T, ctx context.Context, name string) int64 {
	t.Helper()
	ids, err := db.Table("roles").Where("name", "=", name).Pluck[int64](ctx, "id")
	if err != nil || len(ids) != 1 {
		t.Fatalf("role %q ids = %v, %v", name, ids, err)
	}

	return ids[0]
}

func permissionIDOf(t *testing.T, ctx context.Context, name string) int64 {
	t.Helper()
	ids, err := db.Table("permissions").Where("name", "=", name).Pluck[int64](ctx, "id")
	if err != nil || len(ids) != 1 {
		t.Fatalf("permission %q ids = %v, %v", name, ids, err)
	}

	return ids[0]
}

func actingAsFleetUser(t *testing.T, client *laraveltest.Client, email string) *laraveltest.Client {
	t.Helper()
	user := fleetUser(t, client.Context(), email)

	return client.ActingAs(&user)
}

func grantAcmeRole(t *testing.T, client *laraveltest.Client, email, name string, permissions ...string) {
	t.Helper()
	ctx := spatie.WithTeam(client.Context(), "1")
	registrar := spatie.From(ctx)
	if _, err := registrar.CreateRole(ctx, name, "web"); err != nil {
		t.Fatal(err)
	}
	refs := []spatie.Ref{}
	for _, name := range permissions {
		refs = append(refs, spatie.Name(name))
	}
	if err := registrar.SyncRolePermissions(ctx, spatie.Name(name), "web", refs...); err != nil {
		t.Fatal(err)
	}
	if email == "" {
		return
	}
	user := fleetUser(t, ctx, email)
	if err := spatie.AssignRole(ctx, &user, spatie.Name(name)); err != nil {
		t.Fatal(err)
	}
}

func assertEscalation(t *testing.T, body string) {
	t.Helper()
	if !strings.Contains(body, "You can't grant permissions you don't have.") {
		t.Fatalf("body = %s, want the escalation message", body)
	}
}

func TestSuperAdminSeesRolesPermissionsAndEveryCompany(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	page := visitPanelPage(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin")

	if labels := teamOptionsOf(t, page); !slices.Equal(labels, []string{"All companies", "Acme Holdings", "Globex Corporation", "Initech Partners"}) {
		t.Fatalf("team options = %v", labels)
	}
	keys := navigationKeysOf(page)
	for _, key := range []string{"roles", "permissions", "users"} {
		if !slices.Contains(keys, key) {
			t.Fatalf("navigation = %v, missing %s", keys, key)
		}
	}
	validatePageProps(t, "dashboard", page.Props)
}

func TestCoordinatorSwitcherOffersOnlyAcme(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	page := visitPanelPage(t, actingAsFleetUser(t, client, "coordinator@acme.test"), "/admin")

	if labels := teamOptionsOf(t, page); !slices.Equal(labels, []string{"Acme Holdings"}) {
		t.Fatalf("team options = %v", labels)
	}
}

func TestCoordinatorCantSwitchToTheSystemTeam(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	actingAsFleetUser(t, client, "coordinator@acme.test").From("/admin").PostJSON("/admin/team", map[string]any{"team": "0"}).
		AssertUnprocessable()
}

func TestAnExecutiveWithoutRolesIsKeptOut(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	actingAsFleetUser(t, client, "jane@acme.test").Get("/admin").AssertForbidden()
}

func TestViewerCanViewVehiclesButNotChangeThem(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	viewer := actingAsFleetUser(t, client, "robert@acme.test")

	page := visitPanelPage(t, viewer, "/admin/resources/vehicles")

	if canCreate := page.Props["resource"].(map[string]any)["can_create"]; canCreate != false {
		t.Fatalf("can_create = %v, want false", canCreate)
	}
	rows := rowsOf(t, page)
	if len(rows) == 0 {
		t.Fatal("the viewer sees no vehicles")
	}
	for _, row := range rows {
		can := row["can"].(map[string]any)
		if can["update"] != false || can["delete"] != false {
			t.Fatalf("row %v can = %v, want no update or delete", row["id"], can)
		}
	}
	viewer.Get("/admin/resources/vehicles/new").AssertForbidden()
}

func TestASuperAdminRoleHeldInACompanyGrantsNothing(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	ctx := spatie.WithTeam(client.Context(), "1")
	jane := fleetUser(t, ctx, "jane@acme.test")
	if err := spatie.AssignRole(ctx, &jane, spatie.Name("super-admin")); err != nil {
		t.Fatal(err)
	}

	page := visitPanelPage(t, client.ActingAs(&jane), "/admin")

	if labels := teamOptionsOf(t, page); !slices.Equal(labels, []string{"Acme Holdings"}) {
		t.Fatalf("team options = %v", labels)
	}
	client.ActingAs(&jane).Get("/admin/resources/vehicles").AssertForbidden()
}

func TestCodeRolesAndGeneratedPermissionsAreLocked(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	ctx := client.Context()
	admin := actingAsFleetUser(t, client, "admin@fleet.test")

	admin.PutJSON(fmt.Sprintf("/admin/resources/roles/%d", roleIDOf(t, ctx, "fleet-manager")), map[string]any{"name": "fleet-boss"}).
		AssertForbidden()
	admin.WithHeader("Accept", "application/json").Delete(fmt.Sprintf("/admin/resources/permissions/%d", permissionIDOf(t, ctx, "view vehicles"))).AssertForbidden()
	viewer := fmt.Sprintf("/admin/resources/roles/%d", roleIDOf(t, ctx, "viewer"))
	admin.From("/admin").PostJSON("/admin/team", map[string]any{"team": "1"}).AssertRedirect("/admin")
	admin.WithoutRedirects().PutJSON(viewer, map[string]any{"permissions": []any{"view vehicles", "update vehicles"}}).AssertRedirect(viewer)
}

func TestRolesShowWhereTheyreManaged(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	page := visitPanelPage(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/roles")

	managed := map[string]any{}
	for _, row := range rowsOf(t, page) {
		values := row["values"].(map[string]any)
		managed[values["name"].(string)] = values["managed"]
	}
	want := map[string]any{"fleet-manager": "code", "super-admin": "code"}
	for name, where := range want {
		if managed[name] != where {
			t.Fatalf("managed = %v, want %s in %s", managed, name, where)
		}
	}
	if _, listed := managed["viewer"]; listed {
		t.Fatalf("the system team lists Acme's viewer role: %v", managed)
	}
	validatePageProps(t, "resource-index", page.Props)
}

func TestAcmeListsGlobalAndAcmeRolesButNotSuperAdmin(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := actingAsFleetUser(t, client, "admin@fleet.test")
	admin.From("/admin").PostJSON("/admin/team", map[string]any{"team": "1"}).AssertRedirect("/admin")

	names := []string{}
	for _, row := range rowsOf(t, visitPanelPage(t, admin, "/admin/resources/roles")) {
		names = append(names, row["values"].(map[string]any)["name"].(string))
	}
	slices.Sort(names)

	if !slices.Equal(names, []string{"fleet-manager", "viewer"}) {
		t.Fatalf("roles in Acme = %v", names)
	}
}

func TestUsersAreScopedToTheCompany(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	page := visitPanelPage(t, actingAsFleetUser(t, client, "coordinator@acme.test"), "/admin/resources/users")

	ids := rowIDsOf(rowsOf(t, page))
	slices.Sort(ids)
	if !slices.Equal(ids, []float64{2, 3, 4, 5}) {
		t.Fatalf("user ids = %v, want Acme's", ids)
	}
}

func TestUserFormOffersAcmeRolesWithoutSuperAdmin(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	page := visitPanelPage(t, actingAsFleetUser(t, client, "coordinator@acme.test"), "/admin/resources/users/3/edit")

	offered := []string{}
	for _, field := range page.Props["fields"].([]any) {
		described := field.(map[string]any)
		if described["attribute"] != "roles" {
			continue
		}
		for _, option := range described["options"].([]any) {
			offered = append(offered, option.(map[string]any)["value"].(string))
		}
	}
	if !slices.Equal(offered, []string{"fleet-manager", "viewer"}) {
		t.Fatalf("roles offered = %v", offered)
	}
	validatePageProps(t, "resource-form", page.Props)
}

func TestCoordinatorCantAssignARoleCarryingPermissionsTheyLack(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	grantAcmeRole(t, client, "", "auditor", "view vehicles", "delete roles")

	body := actingAsFleetUser(t, client, "coordinator@acme.test").
		PutJSON("/admin/resources/users/3", map[string]any{"roles": []any{"auditor"}}).
		AssertUnprocessable().Body

	assertEscalation(t, body)
}

func TestCoordinatorCanAssignARoleTheyFullyHold(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	actingAsFleetUser(t, client, "coordinator@acme.test").WithoutRedirects().
		PutJSON("/admin/resources/users/3", map[string]any{"roles": []any{"viewer"}}).
		AssertRedirect("/admin/resources/users/3")
}

func TestCoordinatorCantTickAPermissionTheyLack(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	grantAcmeRole(t, client, "coordinator@acme.test", "role-editor", "view roles", "update roles")
	viewer := roleIDOf(t, client.Context(), "viewer")

	body := actingAsFleetUser(t, client, "coordinator@acme.test").
		PutJSON(fmt.Sprintf("/admin/resources/roles/%d", viewer), map[string]any{"permissions": []any{"view vehicles", "delete roles"}}).
		AssertUnprocessable().Body

	assertEscalation(t, body)
}

func TestCodeModeLocksRolesAndPermissions(t *testing.T) {
	config := admin.Permissions
	config.Mode = permission.Code
	client := clientWithPanel(t, func(options *panel.Options) {
		options.Resources = admin.Resources()
		if err := activity.Install(options, admin.Activity); err != nil {
			t.Fatal(err)
		}
		if err := permission.Install[models.User](options, config); err != nil {
			t.Fatal(err)
		}
	})
	superAdmin := actingAsFleetUser(t, client, "admin@fleet.test")

	superAdmin.Get("/admin/resources/roles/new").AssertForbidden()
	superAdmin.PostJSON("/admin/resources/permissions", map[string]any{"name": "export vehicles"}).AssertForbidden()
	superAdmin.From("/admin").PostJSON("/admin/team", map[string]any{"team": "1"}).AssertRedirect("/admin")
	superAdmin.PutJSON(fmt.Sprintf("/admin/resources/roles/%d", roleIDOf(t, client.Context(), "viewer")), map[string]any{"name": "watcher"}).
		AssertForbidden()
}

func TestSyncIsIdempotentAndNeverDeletes(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	ctx := client.Context()
	if _, err := spatie.From(ctx).FindOrCreatePermission(ctx, "export vehicles", "web"); err != nil {
		t.Fatal(err)
	}
	before, err := db.Table("permissions").Count(ctx)
	if err != nil {
		t.Fatal(err)
	}

	for range 2 {
		if err := permission.Sync(ctx, admin.Permissions, admin.PermissionResources()...); err != nil {
			t.Fatal(err)
		}
	}

	after, err := db.Table("permissions").Count(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if after != before {
		t.Fatalf("permissions = %d after syncing, want %d", after, before)
	}
	permissionIDOf(t, ctx, "export vehicles")
}

func TestAUserWithoutACompanyListsAnEmptyCompany(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	page := visitPanelPage(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/users")

	for _, row := range rowsOf(t, page) {
		if row["id"] == float64(1) && row["values"].(map[string]any)["company_id"] != nil {
			t.Fatalf("Ada's company = %v, want null", row["values"].(map[string]any)["company_id"])
		}
	}
	validatePageProps(t, "resource-index", page.Props)
}

func TestACompanyCantChangeARoleSharedByEveryTeam(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	ctx := client.Context()
	system := spatie.WithTeam(ctx, "0")
	if _, err := spatie.From(system).CreateGlobalRole(system, "auditor", "web"); err != nil {
		t.Fatal(err)
	}
	grantAcmeRole(t, client, "coordinator@acme.test", "role-editor", "view roles", "update roles", "delete roles")
	auditor := fmt.Sprintf("/admin/resources/roles/%d", roleIDOf(t, ctx, "auditor"))
	coordinator := actingAsFleetUser(t, client, "coordinator@acme.test")

	coordinator.PutJSON(auditor, map[string]any{"permissions": []any{"view vehicles"}}).AssertForbidden()
	coordinator.WithHeader("Accept", "application/json").Delete(auditor).AssertForbidden()
	actingAsFleetUser(t, client, "admin@fleet.test").WithoutRedirects().
		PutJSON(auditor, map[string]any{"permissions": []any{"view vehicles"}}).AssertRedirect(auditor)
}

func TestACompanyCantChangePermissionsSharedByEveryTeam(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	ctx := client.Context()
	if _, err := spatie.From(ctx).FindOrCreatePermission(ctx, "export vehicles", "web"); err != nil {
		t.Fatal(err)
	}
	grantAcmeRole(t, client, "coordinator@acme.test", "permission-editor", "view permissions", "create permissions", "delete permissions")
	coordinator := actingAsFleetUser(t, client, "coordinator@acme.test")

	coordinator.WithHeader("Accept", "application/json").Delete(fmt.Sprintf("/admin/resources/permissions/%d", permissionIDOf(t, ctx, "export vehicles"))).AssertForbidden()
	coordinator.PostJSON("/admin/resources/permissions", map[string]any{"name": "import vehicles"}).AssertForbidden()
}
