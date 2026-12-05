package admin

import (
	"context"
	"fmt"
	"time"

	"go.laravel.com/date"
	"go.laravel.com/model"

	"panel.local/panel"

	"app/models"
	"app/policies"
)

const companyReservations = `car_id IN (SELECT cars.id FROM cars JOIN locations ON locations.id = cars.location_id WHERE locations.company_id = ?)`

var Reservations = panel.Resource[models.Reservation, models.User]{
	Key:   "reservations",
	Label: "Reservations",
	Name:  "Reservation",
	Fields: []panel.Field{
		panel.BelongsTo("Car", "car_id", "cars"),
		panel.DateTime("Starts", "starts_at"),
		panel.DateTime("Ends", "ends_at"),
		panel.Badge("Status", "status").Map(map[string]string{
			"pending":   "info",
			"active":    "success",
			"completed": "neutral",
			"cancelled": "danger",
		}).Filterable(),
		panel.Text("Flight number", "flight_number"),
	},
	Policy: panel.Policy[models.Reservation, models.User]{
		ViewAny: policies.ViewAnyReservation(),
		View:    policies.ViewReservation,
	},
	Scope: reservationScope,
	Lenses: []panel.Lens[models.Reservation, models.User]{
		{Key: "overdue", Label: "Overdue returns", Query: overdueReturns, OrderBy: []panel.Order{panel.Asc("ends_at")}},
		{Key: "airport-pickups", Label: "Upcoming airport pickups", Query: airportPickups, OrderBy: []panel.Order{panel.Asc("starts_at")}},
	},
	Title: func(reservation models.Reservation) string {
		return fmt.Sprintf("Reservation #%d", reservation.ID)
	},
}

func reservationScope(_ context.Context, as *models.User, query *model.Builder[models.Reservation]) (*model.Builder[models.Reservation], error) {
	if as.CompanyID == nil {
		return query, nil
	}

	return query.WhereRaw(companyReservations, *as.CompanyID), nil
}

func overdueReturns(ctx context.Context, _ *models.User, query *model.Builder[models.Reservation]) (*model.Builder[models.Reservation], error) {
	now := date.Now(ctx).UTC().Format(sqlTime)

	return query.WhereEq("status", "active").WhereRaw("datetime(ends_at) < datetime(?)", now), nil
}

func airportPickups(ctx context.Context, _ *models.User, query *model.Builder[models.Reservation]) (*model.Builder[models.Reservation], error) {
	now := date.Now(ctx).UTC()

	return query.
		WhereEq("status", "pending").
		WhereRaw("flight_number IS NOT NULL AND flight_number <> ''").
		WhereRaw("datetime(starts_at) >= datetime(?) AND datetime(starts_at) <= datetime(?)", now.Format(sqlTime), now.Add(48*time.Hour).Format(sqlTime)), nil
}
