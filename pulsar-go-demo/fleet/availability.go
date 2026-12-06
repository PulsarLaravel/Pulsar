package fleet

import (
	"context"
	"time"

	"github.com/spatie/period-go"
	"go.laravel.com/model"

	"app/models"
)

var blockingStatuses = []string{"pending", "active"}

func VehicleAvailable(ctx context.Context, vehicleID int64, starts, ends time.Time, ignoreReservationID int64) (bool, error) {
	return available(ctx, "vehicle_id", "vehicle", vehicleID, starts, ends, ignoreReservationID)
}

func DriverAvailable(ctx context.Context, driverID int64, starts, ends time.Time, ignoreReservationID int64) (bool, error) {
	return available(ctx, "driver_id", "driver", driverID, starts, ends, ignoreReservationID)
}

func available(ctx context.Context, column, morphName string, id int64, starts, ends time.Time, ignoreReservationID int64) (bool, error) {
	requested, err := halfOpen(starts, ends)
	if err != nil {
		return false, err
	}

	reservations, err := model.Query[models.Reservation]().
		WhereEq(column, id).
		WhereIn("status", blockingStatuses).
		WhereNe("id", ignoreReservationID).
		WhereLt("starts_at", ends).
		WhereGt("ends_at", starts).
		Get(ctx)
	if err != nil {
		return false, err
	}

	unavailabilities, err := model.Query[models.Unavailability]().
		WhereEq("unavailable_type", morphName).
		WhereEq("unavailable_id", id).
		WhereLt("starts_at", ends).
		WhereGt("ends_at", starts).
		Get(ctx)
	if err != nil {
		return false, err
	}

	for _, reservation := range reservations {
		if overlaps, err := overlapsWith(requested, reservation.StartsAt, reservation.EndsAt); err != nil || overlaps {
			return false, err
		}
	}
	for _, unavailability := range unavailabilities {
		if overlaps, err := overlapsWith(requested, unavailability.StartsAt, unavailability.EndsAt); err != nil || overlaps {
			return false, err
		}
	}
	return true, nil
}

func halfOpen(starts, ends time.Time) (period.Period, error) {
	return period.New(starts.UTC(), ends.UTC(), period.WithPrecision(period.Second), period.WithBoundaries(period.ExcludeEnd))
}

func overlapsWith(requested period.Period, starts, ends time.Time) (bool, error) {
	existing, err := halfOpen(starts, ends)
	if err != nil {
		return false, err
	}
	return requested.OverlapsWith(existing)
}
