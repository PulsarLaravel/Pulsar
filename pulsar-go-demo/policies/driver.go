package policies

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"app/models"
)

func ViewAnyDriver() auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return auth.Allow(user.IsAdmin)
	}
}

func CreateDriver() auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return auth.Allow(user.IsAdmin)
	}
}

func ViewDriver(driver *models.Driver) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		return manageLocation(ctx, user, driver.LocationID)
	}
}

func UpdateDriver(driver *models.Driver) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		return manageLocation(ctx, user, driver.LocationID)
	}
}

func DeleteDriver(driver *models.Driver) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		if err := manageLocation(ctx, user, driver.LocationID); err != nil {
			return err
		}

		hasReservations, err := model.Query[models.Reservation]().WhereEq("driver_id", driver.ID).Exists(ctx)
		if err != nil {
			return err
		}
		if hasReservations {
			return auth.Deny("This driver has reservations and can't be deleted.")
		}

		return nil
	}
}
