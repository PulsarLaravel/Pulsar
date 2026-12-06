package admin

import (
	"context"
	"fmt"
	"strconv"
	"time"

	calendarlinks "github.com/spatie/calendar-links-go"
	"go.laravel.com/date"
	"go.laravel.com/model"

	"panel.local/panel"
	"panel.local/panel/activity"
	"panel.local/panel/media"

	"app/fleet"
	"app/models"
	"app/policies"
)

const companyReservations = `vehicle_id IN (SELECT vehicles.id FROM vehicles JOIN locations ON locations.id = vehicles.location_id WHERE locations.company_id = ?)`

var Reservations = panel.Resource[models.Reservation, models.User]{
	Key:   "reservations",
	Label: "Reservations",
	Group: "Fleet",
	Icon:  "calendar-check",
	Name:  "Reservation",
	Fields: []panel.Field{
		panel.BelongsTo("Vehicle", "vehicle_id", "vehicles").Parent(),
		panel.BelongsTo("Executive", "user_id", "users"),
		panel.BelongsTo("Driver", "driver_id", "drivers"),
		panel.DateTime("Starts", "starts_at"),
		panel.DateTime("Ends", "ends_at"),
		panel.Badge("Status", "status").Map(map[string]string{
			"pending":   "info",
			"active":    "success",
			"completed": "neutral",
			"cancelled": "danger",
		}).Filterable(),
		panel.Text("Flight number", "flight_number"),
		panel.DateTime("Arrival", "arrival_at").HideFromIndex(),
		damagePhotosField().HideFromIndex(),
		panel.ComputedContext(panel.URL("Google Calendar", "google_calendar").LinkText("Add to Google Calendar").HideFromIndex(), func(ctx context.Context, reservation models.Reservation) (any, error) {
			return calendarLink(ctx, reservation, (*calendarlinks.Link).Google)
		}),
		panel.ComputedContext(panel.URL("Outlook", "outlook").LinkText("Add to Outlook").HideFromIndex(), func(ctx context.Context, reservation models.Reservation) (any, error) {
			return calendarLink(ctx, reservation, (*calendarlinks.Link).WebOutlook)
		}),
		activity.Field(),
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
	Actions: []panel.Action[models.Reservation, models.User]{
		{
			Key:    "check-out",
			Label:  "Check out",
			Fields: []panel.Field{odometerField(), fuelField(), panel.Text("Notes", "notes").Max(500)},
			Can:    inStatus("pending"),
			Run:    checkOut,
		},
		{
			Key:    "check-in",
			Label:  "Check in",
			Fields: []panel.Field{odometerField(), fuelField(), panel.Text("Notes", "notes").Max(500), panel.Text("Damage", "damage").Max(2000), damagePhotosField()},
			Can:    inStatus("active"),
			Run:    checkIn,
		},
		{
			Key:         "cancel",
			Label:       "Cancel",
			Bulk:        true,
			Destructive: true,
			Confirm:     "Cancel the selected reservations?",
			Can:         inStatus("pending"),
			Run:         cancel,
		},
		{
			Key:    "assign-driver",
			Label:  "Assign driver",
			Fields: []panel.Field{panel.Select("Driver", "driver_id", driverOptions).Required()},
			Can:    inStatus("pending"),
			Run:    assignDriver,
		},
		{
			Key:         "remove-driver",
			Label:       "Remove driver",
			Destructive: true,
			Confirm:     "Remove the driver from this reservation?",
			Can:         pendingWithDriver,
			Run:         removeDriver,
		},
	},
	Title: func(reservation models.Reservation) string {
		return fmt.Sprintf("Reservation #%d", reservation.ID)
	},
}

func reservationScope(ctx context.Context, _ *models.User, query *model.Builder[models.Reservation]) (*model.Builder[models.Reservation], error) {
	company, scoped := policies.TeamCompany(ctx)
	if !scoped {
		return query, nil
	}

	return query.WhereRaw(companyReservations, company), nil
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

func damagePhotosField() panel.Field {
	return media.Images[models.Reservation]("Damage photos", "damage_photos").Accept("image/jpeg", "image/png").MaxFiles(10)
}

func odometerField() panel.Field {
	return panel.Number("Odometer", "odometer").Required().Min(0).Suffix("mi")
}

func fuelField() panel.Field {
	return panel.Number("Fuel", "fuel").Required().Min(0).Max(100).Suffix("%")
}

func inStatus(status string) func(context.Context, *models.User, models.Reservation) (bool, error) {
	return func(_ context.Context, _ *models.User, reservation models.Reservation) (bool, error) {
		return reservation.Status == status, nil
	}
}

func checkOut(ctx context.Context, _ *models.User, reservation models.Reservation, input panel.Input) error {
	return fleet.CheckOut(ctx, reservation.ID, input.Int("odometer"), input.Int("fuel"), input.Text("notes"))
}

func checkIn(ctx context.Context, _ *models.User, reservation models.Reservation, input panel.Input) error {
	return fleet.CheckIn(ctx, reservation.ID, input.Int("odometer"), input.Int("fuel"), input.Text("notes"), input.Text("damage"))
}

func cancel(ctx context.Context, _ *models.User, reservation models.Reservation, _ panel.Input) error {
	return fleet.Cancel(ctx, reservation.ID)
}

func driverOptions(ctx context.Context) ([]panel.Option, error) {
	locations := model.Query[models.Location]().OrderBy("name")
	if company, scoped := policies.TeamCompany(ctx); scoped {
		locations = locations.WhereEq("company_id", company)
	}
	listed, err := locations.Get(ctx)
	if err != nil {
		return nil, err
	}
	options := []panel.Option{}
	for _, location := range listed {
		drivers, err := model.Query[models.Driver]().WhereEq("location_id", location.ID).OrderBy("name").Get(ctx)
		if err != nil {
			return nil, err
		}
		for _, driver := range drivers {
			options = append(options, panel.Option{Value: strconv.FormatInt(driver.ID, 10), Label: driver.Name, Group: location.Name})
		}
	}

	return options, nil
}

func pendingWithDriver(_ context.Context, _ *models.User, reservation models.Reservation) (bool, error) {
	return reservation.Status == "pending" && reservation.DriverID != nil, nil
}

func assignDriver(ctx context.Context, _ *models.User, reservation models.Reservation, input panel.Input) error {
	driverID, err := strconv.ParseInt(input.Text("driver_id"), 10, 64)
	if err != nil {
		return err
	}

	return fleet.AssignDriver(ctx, reservation.ID, driverID)
}

func removeDriver(ctx context.Context, _ *models.User, reservation models.Reservation, _ panel.Input) error {
	return fleet.RemoveDriver(ctx, reservation.ID)
}

func calendarLink(ctx context.Context, reservation models.Reservation, render func(*calendarlinks.Link, ...calendarlinks.Parameter) string) (any, error) {
	vehicle, err := model.Query[models.Vehicle]().Find(ctx, reservation.VehicleID)
	if err != nil {
		return nil, err
	}
	location, err := model.Query[models.Location]().Find(ctx, vehicle.LocationID)
	if err != nil {
		return nil, err
	}
	zone, err := time.LoadLocation(location.Timezone)
	if err != nil {
		return nil, nil
	}
	link, err := calendarlinks.New("Reservation: "+Vehicles.Title(vehicle), reservation.StartsAt.In(zone), reservation.EndsAt.In(zone))
	if err != nil {
		return nil, err
	}
	link.Address = location.Name + ", " + location.Address + ", " + location.City

	return render(link), nil
}
