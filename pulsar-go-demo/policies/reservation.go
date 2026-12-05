package policies

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"app/models"
)

func ViewAnyReservation() auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return auth.Allow(user.IsAdmin)
	}
}

func ViewReservation(reservation *models.Reservation) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		car, err := model.Find[models.Car](ctx, reservation.CarID)
		if err != nil {
			return err
		}

		return manageLocation(ctx, user, car.LocationID)
	}
}
