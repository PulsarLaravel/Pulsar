package admin

import (
	"panel.local/panel"
	"panel.local/panel/permission"
)

var Permissions = permission.Config{
	Roles: []permission.Role{
		{Name: "super-admin"},
		{Name: "fleet-manager", Permissions: append(
			permission.Names(Cars, Companies, Drivers, Locations, Reservations, Unavailabilities),
			"view roles", "view permissions", "view users", "update users",
		)},
	},
}

func Resources() []panel.ResourceDefinition {
	return []panel.ResourceDefinition{Cars, Companies, Drivers, Locations, Reservations, Unavailabilities, Users}
}
