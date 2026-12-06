package policies

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"app/models"
)

func ViewAnyReservation() auth.Ability[models.User] {
	return allowed("view reservations")
}

func ViewReservation(reservation *models.Reservation) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		vehicle, err := model.Find[models.Vehicle](ctx, reservation.VehicleID)
		if err != nil {
			return err
		}

		return atLocation(vehicle.LocationID, "view reservations")(ctx, user)
	}
}
