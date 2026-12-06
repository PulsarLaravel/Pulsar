package seeders

import (
	"context"

	spatie "github.com/spatie/laravel-permission-go"
	"go.laravel.com/db"
	"go.laravel.com/model"

	"panel.local/panel/permission"

	"app/admin"
	"app/models"
	"app/policies"
)

var viewerPermissions = []string{"view vehicles", "view companies", "view drivers", "view locations", "view reservations", "view unavailabilities"}

func seedRoles(ctx context.Context) error {
	for _, table := range []string{"model_has_roles", "model_has_permissions"} {
		if _, err := db.Table(table).Delete(ctx); err != nil {
			return err
		}
	}
	if _, err := db.Table("roles").Where("team_id", "!=", "").Delete(ctx); err != nil {
		return err
	}
	if err := permission.Sync(ctx, admin.Permissions, admin.PermissionResources()...); err != nil {
		return err
	}

	acme := spatie.WithTeam(ctx, "1")
	registrar := spatie.From(acme)
	if _, err := registrar.CreateRole(acme, "viewer", "web"); err != nil {
		return err
	}
	refs := []spatie.Ref{}
	for _, name := range viewerPermissions {
		refs = append(refs, spatie.Name(name))
	}
	if err := registrar.SyncRolePermissions(acme, spatie.Name("viewer"), "web", refs...); err != nil {
		return err
	}

	assignments := []struct{ email, team, role string }{
		{"admin@fleet.test", policies.SystemTeam, "super-admin"},
		{"coordinator@acme.test", "1", "fleet-manager"},
		{"robert@acme.test", "1", "viewer"},
	}
	for _, assignment := range assignments {
		if err := assignRole(ctx, assignment.email, assignment.team, assignment.role); err != nil {
			return err
		}
	}

	return nil
}

func assignRole(ctx context.Context, email, team, role string) error {
	user, err := model.Query[models.User]().WhereEq("email", email).First(ctx)
	if err != nil {
		return err
	}

	return spatie.AssignRole(spatie.WithTeam(ctx, team), &user, spatie.Name(role))
}
