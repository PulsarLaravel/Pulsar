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
		panel.ValueMetric("cars-out", "Cars out today", Reservations, carsOut),
		panel.ValueMetric("completed", "Completed reservations", Reservations, completedReservations).Ranges(7, 30),
		panel.TrendMetric("reservations-per-day", "Reservations per day", Reservations, "starts_at").Ranges(7, 14, 30),
		panel.PartitionMetric("cars-by-status", "Cars by status", Cars, "status"),
		panel.PartitionMetric("cars-by-fuel", "Cars by fuel type", Cars, "fuel_type"),
		panel.ProgressMetric("utilization", "Utilization per location", Cars, utilization),
	},
}

const overlaps = "datetime(starts_at) < datetime(?) AND datetime(ends_at) > datetime(?)"

func carsOut(ctx context.Context, _ *models.User, query *model.Builder[models.Reservation], period panel.Period) (int, error) {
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

func utilization(ctx context.Context, _ *models.User, query *model.Builder[models.Car]) ([]panel.Bar, error) {
	cars, err := query.Get(ctx)
	if err != nil {
		return nil, err
	}
	locationIDs := []int64{}
	carIDs := []int64{}
	for _, car := range cars {
		locationIDs = append(locationIDs, car.LocationID)
		carIDs = append(carIDs, car.ID)
	}
	locations, err := model.Query[models.Location]().WhereIn("id", locationIDs).OrderBy("name").Get(ctx)
	if err != nil {
		return nil, err
	}
	now := date.Now(ctx).UTC().Format(sqlTime)
	active, err := model.Query[models.Reservation]().
		WhereEq("status", "active").
		WhereIn("car_id", carIDs).
		WhereRaw(overlaps, now, now).
		Get(ctx)
	if err != nil {
		return nil, err
	}
	busy := map[int64]bool{}
	for _, reservation := range active {
		busy[reservation.CarID] = true
	}

	bars := make([]panel.Bar, 0, len(locations))
	for _, location := range locations {
		bar := panel.Bar{Label: location.Name}
		for _, car := range cars {
			if car.LocationID != location.ID {
				continue
			}
			bar.Target++
			if busy[car.ID] {
				bar.Value++
			}
		}
		bars = append(bars, bar)
	}

	return bars, nil
}
