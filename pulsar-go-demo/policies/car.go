package policies

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"panel.local/panel/permission"

	"app/models"
)

func ViewAnyCar() auth.Ability[models.User] {
	return allowed("view cars")
}

func CreateCar() auth.Ability[models.User] {
	return allowed("create cars")
}

func ViewCar(car *models.Car) auth.Ability[models.User] {
	return atLocation(car.LocationID, "view cars")
}

func UpdateCar(car *models.Car) auth.Ability[models.User] {
	return atLocation(car.LocationID, "update cars")
}

func DeleteCar(car *models.Car) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		if err := atLocation(car.LocationID, "delete cars")(ctx, user); err != nil {
			return err
		}

		hasReservations, err := model.Query[models.Reservation]().WhereEq("car_id", car.ID).Exists(ctx)
		if err != nil {
			return err
		}
		if hasReservations {
			return auth.Deny("This car has reservations and can't be deleted.")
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
