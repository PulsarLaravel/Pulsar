package admin

import (
	"context"
	"fmt"
	"strconv"
	"time"

	"go.laravel.com/date"
	"go.laravel.com/model"
	"go.laravel.com/validation"
	"go.laravel.com/web"

	"panel.local/panel"
	"panel.local/panel/activity"
	"panel.local/panel/media"
	"panel.local/panel/tags"

	"app/models"
	"app/policies"
)

var Vehicles = panel.Resource[models.Vehicle, models.User]{
	Key:   "vehicles",
	Label: "Vehicles",
	Group: "Fleet",
	Icon:  "car",
	Name:  "Vehicle",
	Fields: []panel.Field{
		panel.Number("Year", "year").Required().Min(1990).Max(2100),
		panel.Text("Make", "make").Required().Max(60).Searchable(),
		panel.Text("Model", "model").Required().Max(60).Searchable(),
		panel.Text("VIN", "vin").Required().Max(17).Unique().Searchable().HideFromIndex(),
		panel.Text("License plate", "license_plate").Required().Max(12).Unique().Searchable().Messages(map[string]string{
			"required": "Every vehicle needs a license plate.",
			"unique":   "That plate is already registered to another vehicle.",
		}),
		panel.BelongsTo("Location", "location_id", "locations").Required().Filterable().Parent(),
		panel.Color("Color", "color").HideFromIndex(),
		panel.Number("Mileage", "mileage").Required().Min(0).Suffix("mi").Grouped(),
		panel.Select("Fuel type", "fuel_type", fuelOptions).Required().Filterable(),
		panel.Number("Seats", "seats").Required().Min(1).Max(9).HideFromIndex(),
		panel.Badge("Status", "status").Map(map[string]string{"available": "success", "out": "info", "maintenance": "warning"}).Filterable(),
		tags.Field[models.Vehicle]("Features", "features", "features"),
		panel.Markdown("Notes", "notes"),
		media.Images[models.Vehicle]("Photos", "photos").Accept("image/jpeg", "image/png"),
		media.File[models.Vehicle]("Registration", "registration").Accept("application/pdf"),
		panel.DateTime("Updated", "updated_at"),
		panel.HasMany("Reservations", "reservations", "reservations", "vehicle_id").Tab("Bookings"),
		panel.MorphMany("Unavailabilities", "unavailabilities", "unavailabilities", "unavailable").Tab("Bookings"),
		activity.Field().Collapsed(),
	},
	Policy: panel.Policy[models.Vehicle, models.User]{
		ViewAny: policies.ViewAnyVehicle(),
		Create:  policies.CreateVehicle(),
		View:    policies.ViewVehicle,
		Update:  policies.UpdateVehicle,
		Delete:  policies.DeleteVehicle,
	},
	Scope: vehicleScope,
	Filters: []panel.Filter[models.Vehicle, models.User]{
		panel.DateRangeFilter("available", "Available between", availableBetween),
		tags.Filter[models.Vehicle, models.User]("feature", "Feature", "features"),
	},
	Lenses: []panel.Lens[models.Vehicle, models.User]{
		{
			Key:     "high-mileage",
			Label:   "High mileage",
			Query:   highMileage,
			OrderBy: []panel.Order{panel.Desc("mileage")},
			Fields: []panel.Field{
				panel.Number("Year", "year"),
				panel.Text("Make", "make"),
				panel.Text("Model", "model"),
				panel.Text("License plate", "license_plate"),
				panel.BelongsTo("Location", "location_id", "locations"),
				panel.Number("Mileage", "mileage").Suffix("mi").Grouped(),
			},
		},
	},
	Actions: []panel.Action[models.Vehicle, models.User]{
		{
			Key:   "take-out-of-rotation",
			Label: "Take out of rotation",
			Bulk:  true,
			Fields: []panel.Field{
				panel.Date("From", "from").Required(),
				panel.Date("Until", "until").Required(),
				panel.Select("Reason", "reason", rotationReasons).Required(),
			},
			Run: takeOutOfRotation,
		},
	},
	Title: func(vehicle models.Vehicle) string {
		return fmt.Sprintf("%d %s %s · %s", vehicle.Year, vehicle.Make, vehicle.Model, vehicle.LicensePlate)
	},
}

func vehicleScope(ctx context.Context, as *models.User, query *model.Builder[models.Vehicle]) (*model.Builder[models.Vehicle], error) {
	return atCompanyLocations(ctx, as, query)
}

const vehicleIsFree = `NOT EXISTS (
	SELECT 1 FROM unavailabilities
	WHERE unavailable_type = 'vehicle' AND unavailable_id = vehicles.id AND datetime(starts_at) < datetime(?) AND datetime(ends_at) > datetime(?)
) AND NOT EXISTS (
	SELECT 1 FROM reservations
	WHERE vehicle_id = vehicles.id AND status IN ('pending', 'active') AND datetime(starts_at) < datetime(?) AND datetime(ends_at) > datetime(?)
)`

const sqlTime = "2006-01-02 15:04:05"

func availableBetween(_ context.Context, _ *models.User, query *model.Builder[models.Vehicle], from, to *date.Date) (*model.Builder[models.Vehicle], error) {
	start := "0001-01-01 00:00:00"
	if from != nil {
		start = from.In(time.UTC).Format(sqlTime)
	}
	end := "9999-12-31 23:59:59"
	if to != nil {
		end = to.AddDays(1).In(time.UTC).Format(sqlTime)
	}

	return query.WhereRaw(vehicleIsFree, end, start, end, start), nil
}

func highMileage(_ context.Context, _ *models.User, query *model.Builder[models.Vehicle]) (*model.Builder[models.Vehicle], error) {
	return query.WhereGe("mileage", 20000), nil
}

func fuelOptions(context.Context) ([]panel.Option, error) {
	return []panel.Option{
		{Value: "gas", Label: "Gas"},
		{Value: "diesel", Label: "Diesel"},
		{Value: "hybrid", Label: "Hybrid"},
		{Value: "ev", Label: "EV"},
	}, nil
}

func rotationReasons(context.Context) ([]panel.Option, error) {
	return []panel.Option{
		{Value: "cleaning", Label: "Cleaning"},
		{Value: "maintenance", Label: "Maintenance"},
		{Value: "other", Label: "Other"},
	}, nil
}

func takeOutOfRotation(ctx context.Context, user *models.User, vehicle models.Vehicle, input panel.Input) error {
	from := input.Date("from")
	until := input.Date("until")
	if until.Before(from) {
		var invalid validation.Errors
		invalid.Add("until", "The until date must be on or after the from date.")

		return &web.InputError{Fields: invalid}
	}

	err := model.Create(ctx, &models.Unavailability{
		UnavailableType: "vehicle",
		UnavailableID:   vehicle.ID,
		StartsAt:        from.In(time.UTC),
		EndsAt:          until.AddDays(1).In(time.UTC),
		Reason:          input.Text("reason"),
	})
	if err != nil {
		return err
	}

	location, err := model.Query[models.Location]().Find(ctx, vehicle.LocationID)
	if err != nil {
		return err
	}

	return panel.Notify(ctx, user, panel.Message{
		Text:   vehicle.LicensePlate + " is out of rotation",
		Type:   "warning",
		Icon:   "wrench",
		Action: &panel.NotificationAction{Label: "View", URL: fmt.Sprintf("/admin/resources/vehicles/%d", vehicle.ID)},
		Team:   strconv.FormatInt(location.CompanyID, 10),
	})
}
