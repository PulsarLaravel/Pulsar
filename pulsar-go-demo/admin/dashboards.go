package admin

import (
	"context"

	"go.laravel.com/date"
	"go.laravel.com/model"

	"panel.local/panel"

	"app/models"
)

var Fleet = panel.Dashboard{
	Key:   "fleet",
	Label: "Fleet overview",
	Icon:  "layout-dashboard",
	Metrics: []panel.Metric{
		panel.ValueMetric("vehicles-out", "Vehicles out today", Reservations, vehiclesOut),
		panel.ValueMetric("completed", "Completed reservations", Reservations, completedReservations).Ranges(7, 30),
		panel.TrendMetric("reservations-per-day", "Reservations per day", Reservations, "starts_at").Ranges(7, 14, 30),
		panel.PartitionMetric("vehicles-by-status", "Vehicles by status", Vehicles, "status"),
		panel.PartitionMetric("vehicles-by-fuel", "Vehicles by fuel type", Vehicles, "fuel_type"),
		panel.ProgressMetric("utilization", "Utilization per location", Vehicles, utilization),
	},
}

const overlaps = "datetime(starts_at) < datetime(?) AND datetime(ends_at) > datetime(?)"

func vehiclesOut(ctx context.Context, _ *models.User, query *model.Builder[models.Reservation], period panel.Period) (int, error) {
	return query.
		WhereEq("status", "active").
		WhereRaw(overlaps, period.End.Format(sqlTime), period.Start.Format(sqlTime)).
		Count(ctx)
}

func completedReservations(ctx context.Context, _ *models.User, query *model.Builder[models.Reservation], period panel.Period) (int, error) {
	return query.
		WhereEq("status", "completed").
		WhereRaw("datetime(ends_at) >= datetime(?) AND datetime(ends_at) < datetime(?)", period.Start.Format(sqlTime), period.End.Format(sqlTime)).
		Count(ctx)
}

func utilization(ctx context.Context, _ *models.User, query *model.Builder[models.Vehicle]) ([]panel.Bar, error) {
	vehicles, err := query.Get(ctx)
	if err != nil {
		return nil, err
	}
	locationIDs := []int64{}
	vehicleIDs := []int64{}
	for _, vehicle := range vehicles {
		locationIDs = append(locationIDs, vehicle.LocationID)
		vehicleIDs = append(vehicleIDs, vehicle.ID)
	}
	locations, err := model.Query[models.Location]().WhereIn("id", locationIDs).OrderBy("name").Get(ctx)
	if err != nil {
		return nil, err
	}
	now := date.Now(ctx).UTC().Format(sqlTime)
	active, err := model.Query[models.Reservation]().
		WhereEq("status", "active").
		WhereIn("vehicle_id", vehicleIDs).
		WhereRaw(overlaps, now, now).
		Get(ctx)
	if err != nil {
		return nil, err
	}
	busy := map[int64]bool{}
	for _, reservation := range active {
		busy[reservation.VehicleID] = true
	}

	bars := make([]panel.Bar, 0, len(locations))
	for _, location := range locations {
		bar := panel.Bar{Label: location.Name}
		for _, vehicle := range vehicles {
			if vehicle.LocationID != location.ID {
				continue
			}
			bar.Target++
			if busy[vehicle.ID] {
				bar.Value++
			}
		}
		bars = append(bars, bar)
	}

	return bars, nil
}
