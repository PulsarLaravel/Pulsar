package migrations

import (
	"go.laravel.com/db"
	"panel.local/panel/activity"
)

var All = []db.Migration{
	{Name: "0001_01_01_000000_create_users_table", Run: createUsersTable},
	{Name: "0001_01_01_000001_create_cache_table", Run: createCacheTable},
	{Name: "0001_01_01_000002_create_jobs_table", Run: createJobsTable},
	{Name: "2026_12_04_000000_create_fleet_tables", Run: createFleetTables},
	{Name: "2026_12_04_000001_drop_is_admin_from_users", Run: dropIsAdminFromUsers},
	{Name: "2026_12_05_000000_add_preferences_to_users", Run: addPreferencesToUsers},
	{Name: "2026_12_05_000001_add_pickup_instructions_to_locations", Run: addPickupInstructionsToLocations},
	{Name: "2026_12_05_000003_rename_cars_to_vehicles", Run: renameCarsToVehicles},
	activity.Migration,
}
