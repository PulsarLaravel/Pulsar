package policies

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"app/models"
)

func ViewAnyCar() auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return auth.Allow(user.IsAdmin)
	}
}

func CreateCar() auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return auth.Allow(user.IsAdmin)
	}
}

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

func DeleteCar(car *models.Car) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		if err := manageCar(ctx, user, car); err != nil {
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
