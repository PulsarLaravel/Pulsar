package fleet

import (
	"context"
	"errors"
	"fmt"
	"time"

	"go.laravel.com/db"
	"go.laravel.com/model"
	"go.laravel.com/validation"
	"go.laravel.com/web"

	"app/models"
)

type ReservationInput struct {
	UserID    int64
	VehicleID int64
	DriverID  *int64
	StartsAt  time.Time
	EndsAt    time.Time
}

func ValidateReservation(ctx context.Context, input ReservationInput) error {
	var invalid validation.Errors

	if !input.EndsAt.After(input.StartsAt) {
		invalid.Add("ends_at", "The return must be after the pickup.")
		return &web.InputError{Fields: invalid}
	}

	user, err := findOrInvalid[models.User](ctx, input.UserID, "user_id", "That executive does not exist.", &invalid)
	if err != nil {
		return err
	}
	vehicle, err := findOrInvalid[models.Vehicle](ctx, input.VehicleID, "vehicle_id", "That vehicle does not exist.", &invalid)
	if err != nil {
		return err
	}
	if user == nil || vehicle == nil {
		return &web.InputError{Fields: invalid}
	}

	location, err := model.Find[models.Location](ctx, vehicle.LocationID)
	if err != nil {
		return err
	}

	if user.CompanyID == nil || *user.CompanyID != location.CompanyID {
		invalid.Add("vehicle_id", "That vehicle does not exist.")
		return &web.InputError{Fields: invalid}
	}

	vehicleFree, err := VehicleAvailable(ctx, vehicle.ID, input.StartsAt, input.EndsAt, 0)
	if err != nil {
		return err
	}
	if !vehicleFree {
		invalid.Add("vehicle_id", "That vehicle is not available for those dates.")
	}

	open, err := openAt(location, input.StartsAt)
	if err != nil {
		return err
	}
	if !open {
		invalid.Add("starts_at", "The pickup is outside the location's opening hours.")
	}

	if err := validateDriver(ctx, input, location, &invalid); err != nil {
		return err
	}

	if len(invalid) > 0 {
		return &web.InputError{Fields: invalid}
	}
	return nil
}

func validateDriver(ctx context.Context, input ReservationInput, location models.Location, invalid *validation.Errors) error {
	if input.DriverID == nil {
		return nil
	}

	driver, err := findOrInvalid[models.Driver](ctx, *input.DriverID, "driver_id", "That driver does not exist.", invalid)
	if err != nil || driver == nil {
		return err
	}

	if driver.LocationID != location.ID {
		invalid.Add("driver_id", "That driver is based at another location.")
		return nil
	}

	driverFree, err := DriverAvailable(ctx, driver.ID, input.StartsAt, input.EndsAt, 0)
	if err != nil {
		return err
	}
	if !driverFree {
		invalid.Add("driver_id", "That driver is not available for those dates.")
	}
	return nil
}

func findOrInvalid[M any](ctx context.Context, id int64, field, message string, invalid *validation.Errors) (*M, error) {
	found, err := model.Find[M](ctx, id)
	var missing *db.NotFoundError
	if errors.As(err, &missing) {
		invalid.Add(field, message)
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	return &found, nil
}

func openAt(location models.Location, moment time.Time) (bool, error) {
	if len(location.OpeningHours.V) == 0 {
		return true, nil
	}

	hours, err := parseHours(location)
	if err != nil {
		return false, err
	}
	return hours.IsOpenAt(moment), nil
}

func CheckOut(ctx context.Context, reservationID int64, odometer, fuel int64, notes string) error {
	return transition(ctx, reservationID, "pending", func(reservation *models.Reservation, vehicle *models.Vehicle) error {
		if err := checkReadings(odometer, vehicle.Mileage, "the vehicle's recorded mileage", fuel); err != nil {
			return err
		}
		now := time.Now()
		reservation.Status = "active"
		reservation.CheckOutAt = &now
		reservation.CheckOutOdometer = &odometer
		reservation.CheckOutFuel = &fuel
		reservation.CheckOutNotes = notes

		return nil
	})
}

func CheckIn(ctx context.Context, reservationID int64, odometer, fuel int64, notes, damage string) error {
	return transition(ctx, reservationID, "active", func(reservation *models.Reservation, vehicle *models.Vehicle) error {
		checkedOut := vehicle.Mileage
		if reservation.CheckOutOdometer != nil {
			checkedOut = *reservation.CheckOutOdometer
		}
		if err := checkReadings(odometer, checkedOut, "the check-out reading", fuel); err != nil {
			return err
		}
		now := time.Now()
		reservation.Status = "completed"
		reservation.CheckInAt = &now
		reservation.CheckInOdometer = &odometer
		reservation.CheckInFuel = &fuel
		reservation.CheckInNotes = notes
		if damage != "" {
			reservation.DamageReport = &damage
		}
		vehicle.Mileage = odometer

		return nil
	})
}

func Cancel(ctx context.Context, reservationID int64) error {
	return transition(ctx, reservationID, "pending", func(reservation *models.Reservation, _ *models.Vehicle) error {
		reservation.Status = "cancelled"

		return nil
	})
}

func checkReadings(odometer, minimum int64, minimumLabel string, fuel int64) error {
	var invalid validation.Errors
	if odometer < minimum {
		invalid.Add("odometer", fmt.Sprintf("The odometer can't read less than %s (%d).", minimumLabel, minimum))
	}
	if fuel < 0 || fuel > 100 {
		invalid.Add("fuel", "Fuel must be between 0 and 100 percent.")
	}
	if len(invalid) == 0 {
		return nil
	}

	return &web.InputError{Fields: invalid}
}

func transition(ctx context.Context, reservationID int64, from string, apply func(*models.Reservation, *models.Vehicle) error) error {
	return db.Transaction(ctx, func(ctx context.Context) error {
		reservation, err := model.Find[models.Reservation](ctx, reservationID)
		if err != nil {
			return err
		}
		if reservation.Status != from {
			var invalid validation.Errors
			invalid.Add("status", "A "+reservation.Status+" reservation can't make that change.")
			return &web.InputError{Fields: invalid}
		}

		vehicle, err := model.Find[models.Vehicle](ctx, reservation.VehicleID)
		if err != nil {
			return err
		}

		if err := apply(&reservation, &vehicle); err != nil {
			return err
		}

		if err := model.Save(ctx, &reservation); err != nil {
			return err
		}
		return model.Save(ctx, &vehicle)
	})
}

func AssignDriver(ctx context.Context, reservationID, driverID int64) error {
	return db.Transaction(ctx, func(ctx context.Context) error {
		reservation, err := pendingReservation(ctx, reservationID)
		if err != nil {
			return err
		}
		vehicle, err := model.Find[models.Vehicle](ctx, reservation.VehicleID)
		if err != nil {
			return err
		}
		var invalid validation.Errors
		driver, err := findOrInvalid[models.Driver](ctx, driverID, "driver_id", "That driver does not exist.", &invalid)
		if err != nil {
			return err
		}
		if driver == nil {
			return &web.InputError{Fields: invalid}
		}
		if driver.LocationID != vehicle.LocationID {
			invalid.Add("driver_id", "That driver is based at another location.")
			return &web.InputError{Fields: invalid}
		}
		free, err := DriverAvailable(ctx, driver.ID, reservation.StartsAt, reservation.EndsAt, reservation.ID)
		if err != nil {
			return err
		}
		if !free {
			invalid.Add("driver_id", "That driver is not available for those dates.")
			return &web.InputError{Fields: invalid}
		}

		reservation.DriverID = &driver.ID
		return model.Save(ctx, &reservation)
	})
}

func RemoveDriver(ctx context.Context, reservationID int64) error {
	return db.Transaction(ctx, func(ctx context.Context) error {
		reservation, err := pendingReservation(ctx, reservationID)
		if err != nil {
			return err
		}

		reservation.DriverID = nil
		return model.Save(ctx, &reservation)
	})
}

func pendingReservation(ctx context.Context, reservationID int64) (models.Reservation, error) {
	reservation, err := model.Find[models.Reservation](ctx, reservationID)
	if err != nil {
		return reservation, err
	}
	if reservation.Status != "pending" {
		var invalid validation.Errors
		invalid.Add("status", "A "+reservation.Status+" reservation can't make that change.")
		return reservation, &web.InputError{Fields: invalid}
	}

	return reservation, nil
}
