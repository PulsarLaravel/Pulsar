package migrations

import (
	"context"

	"go.laravel.com/db"
	"go.laravel.com/schema"
)

var vehicleTypeColumns = [][2]string{
	{"unavailabilities", "unavailable_type"},
	{"taggables", "taggable_type"},
	{"media", "owner_type"},
	{"media", "owner_kind"},
	{"activity_log", "subject_type"},
}

func renameCarsToVehicles(ctx context.Context) error {
	if err := schema.Rename(ctx, "cars", "vehicles"); err != nil {
		return err
	}
	err := schema.Alter(ctx, "reservations", func(table *schema.Blueprint) {
		table.RenameColumn("car_id", "vehicle_id")
	})
	if err != nil {
		return err
	}
	for _, target := range vehicleTypeColumns {
		if err := renameStoredType(ctx, target[0], target[1]); err != nil {
			return err
		}
	}

	return renamePermissions(ctx)
}

func renameStoredType(ctx context.Context, table, column string) error {
	present, err := schema.HasColumn(ctx, table, column)
	if err != nil || !present {
		return err
	}
	_, err = db.Table(table).WhereEq(column, "car").Update(ctx, db.Values{column: "vehicle"})

	return err
}

func renamePermissions(ctx context.Context) error {
	present, err := schema.HasTable(ctx, "permissions")
	if err != nil || !present {
		return err
	}
	for _, statement := range synced {
		if _, err := db.Exec(ctx, statement); err != nil {
			return err
		}
	}
	_, err = db.Table("permissions").WhereLike("name", "%cars%", false).Update(ctx, db.Values{"name": db.Raw("replace(name, 'cars', 'vehicles')")})

	return err
}

const syncedVehiclePermissions = "select id from permissions where name like '%vehicles%' and exists (select 1 from permissions original where original.guard_name = permissions.guard_name and original.name = replace(permissions.name, 'vehicles', 'cars'))"

var synced = []string{
	"delete from role_has_permissions where permission_id in (" + syncedVehiclePermissions + ")",
	"delete from model_has_permissions where permission_id in (" + syncedVehiclePermissions + ")",
	"delete from permissions where id in (" + syncedVehiclePermissions + ")",
}
