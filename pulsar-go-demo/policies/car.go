package policies

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"app/models"
)

func ViewCar(car *models.Car) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		return manageCar(ctx, user, car)
	}
}

func UpdateCar(car *models.Car) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		return manageCar(ctx, user, car)
	}
}

func manageCar(ctx context.Context, user *models.User, car *models.Car) error {
	if !user.IsAdmin {
		return auth.DenyAsNotFound()
	}
	if user.CompanyID == nil {
		return nil
	}

	location, err := model.Find[models.Location](ctx, car.LocationID)
	if err != nil {
		return err
	}
	if location.CompanyID != *user.CompanyID {
		return auth.DenyAsNotFound()
	}

	return nil
}
