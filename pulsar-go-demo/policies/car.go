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
		return manageLocation(ctx, user, car.LocationID)
	}
}

func UpdateCar(car *models.Car) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		return manageLocation(ctx, user, car.LocationID)
	}
}

func DeleteCar(car *models.Car) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		if err := manageLocation(ctx, user, car.LocationID); err != nil {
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

// manageLocation allows admins of the company that owns the location, and super admins.
// Anyone else gets a not-found, so records of other companies stay invisible.
func manageLocation(ctx context.Context, user *models.User, locationID int64) error {
	if !user.IsAdmin {
		return auth.DenyAsNotFound()
	}
	if user.CompanyID == nil {
		return nil
	}

	location, err := model.Find[models.Location](ctx, locationID)
	if err != nil {
		return err
	}
	if location.CompanyID != *user.CompanyID {
		return auth.DenyAsNotFound()
	}

	return nil
}
