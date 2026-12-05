package policies

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"app/models"
)

func ViewAnyUnavailability() auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return auth.Allow(user.IsAdmin)
	}
}

func ViewUnavailability(unavailability *models.Unavailability) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		locationID, err := unavailableLocation(ctx, unavailability)
		if err != nil {
			return err
		}

		return manageLocation(ctx, user, locationID)
	}
}

func unavailableLocation(ctx context.Context, unavailability *models.Unavailability) (int64, error) {
	if unavailability.UnavailableType == "driver" {
		driver, err := model.Find[models.Driver](ctx, unavailability.UnavailableID)

		return driver.LocationID, err
	}
	car, err := model.Find[models.Car](ctx, unavailability.UnavailableID)

	return car.LocationID, err
}
