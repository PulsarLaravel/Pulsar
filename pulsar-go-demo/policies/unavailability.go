package policies

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"app/models"
)

func ViewAnyUnavailability() auth.Ability[models.User] {
	return allowed("view unavailabilities")
}

func ViewUnavailability(unavailability *models.Unavailability) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		locationID, err := unavailableLocation(ctx, unavailability)
		if err != nil {
			return err
		}

		return atLocation(locationID, "view unavailabilities")(ctx, user)
	}
}

func unavailableLocation(ctx context.Context, unavailability *models.Unavailability) (int64, error) {
	if unavailability.UnavailableType == "driver" {
		driver, err := model.Find[models.Driver](ctx, unavailability.UnavailableID)

		return driver.LocationID, err
	}
	vehicle, err := model.Find[models.Vehicle](ctx, unavailability.UnavailableID)

	return vehicle.LocationID, err
}
