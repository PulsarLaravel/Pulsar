package policies

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"app/models"
)

func ViewAnyDriver() auth.Ability[models.User] {
	return allowed("view drivers")
}

func CreateDriver() auth.Ability[models.User] {
	return allowed("create drivers")
}

func ViewDriver(driver *models.Driver) auth.Ability[models.User] {
	return atLocation(driver.LocationID, "view drivers")
}

func UpdateDriver(driver *models.Driver) auth.Ability[models.User] {
	return atLocation(driver.LocationID, "update drivers")
}

func DeleteDriver(driver *models.Driver) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		if err := atLocation(driver.LocationID, "delete drivers")(ctx, user); err != nil {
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
