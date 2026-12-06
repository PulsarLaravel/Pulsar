package policies

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"panel.local/panel/permission"

	"app/models"
)

func ViewAnyVehicle() auth.Ability[models.User] {
	return allowed("view vehicles")
}

func CreateVehicle() auth.Ability[models.User] {
	return allowed("create vehicles")
}

func ViewVehicle(vehicle *models.Vehicle) auth.Ability[models.User] {
	return atLocation(vehicle.LocationID, "view vehicles")
}

func UpdateVehicle(vehicle *models.Vehicle) auth.Ability[models.User] {
	return atLocation(vehicle.LocationID, "update vehicles")
}

func DeleteVehicle(vehicle *models.Vehicle) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		if err := atLocation(vehicle.LocationID, "delete vehicles")(ctx, user); err != nil {
			return err
		}

		hasReservations, err := model.Query[models.Reservation]().WhereEq("vehicle_id", vehicle.ID).Exists(ctx)
		if err != nil {
			return err
		}
		if hasReservations {
			return auth.Deny("This vehicle has reservations and can't be deleted.")
		}

		return nil
	}
}

func atLocation(locationID int64, name string) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		if err := manageLocation(ctx, locationID); err != nil {
			return err
		}

		return permission.Allow(ctx, user, name)
	}
}
