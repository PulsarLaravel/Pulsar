package admin

import (
	"context"
	"slices"

	laravel "go.laravel.com"
	"panel.local/panel"
	"panel.local/panel/activity"
	"panel.local/panel/media"
	"panel.local/panel/permission"

	"app/models"
)

var Permissions = permission.Config{
	Roles: []permission.Role{
		{Name: "super-admin"},
		{Name: "fleet-manager", Permissions: append(
			permission.Names(Vehicles, Companies, Drivers, Locations, Reservations, Unavailabilities),
			"view roles", "view permissions", "view users", "update users", "view activity", "use find_available_vehicles",
		)},
	},
	Tools: Tools(),
}

var Activity = activity.Config[models.User]{
	Users: "users",
	Allow: func(ctx context.Context, user *models.User) error {
		return permission.Allow(ctx, user, "view activity")
	},
}

func ActivityListeners() []laravel.Listener {
	return slices.Concat(
		activity.Observe(Vehicles),
		activity.Observe(Companies),
		activity.Observe(Drivers),
		activity.Observe(Locations),
		activity.Observe(Reservations),
		activity.Observe(Unavailabilities),
		activity.Observe(Users),
	)
}

func MediaListeners() []laravel.Listener {
	return []laravel.Listener{
		media.Observe[models.Vehicle](),
		media.Observe[models.Company](),
	}
}

func PermissionResources() []panel.ResourceDefinition {
	return append(Resources(), activity.Resource(Activity, Resources()...))
}

func Resources() []panel.ResourceDefinition {
	return []panel.ResourceDefinition{Vehicles, Companies, Drivers, Locations, Reservations, Unavailabilities, Users}
}
