package admin

import (
	"context"
	"fmt"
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

var Cars = panel.Resource[models.Car, models.User]{
	Key:   "cars",
	Label: "Cars",
	Group: "Fleet",
	Icon:  "car",
	Name:  "Car",
	Fields: []panel.Field{
		panel.Number("Year", "year").Required().Min(1990).Max(2100),
		panel.Text("Make", "make").Required().Max(60).Searchable(),
		panel.Text("Model", "model").Required().Max(60).Searchable(),
		panel.Text("VIN", "vin").Required().Max(17).Unique().Searchable().HideFromIndex(),
		panel.Text("License plate", "license_plate").Required().Max(12).Unique().Searchable().Messages(map[string]string{
			"required": "Every car needs a license plate.",
			"unique":   "That plate is already registered to another car.",
		}),
		panel.BelongsTo("Location", "location_id", "locations").Required().Filterable(),
		panel.Color("Color", "color").HideFromIndex(),
		panel.Number("Mileage", "mileage").Required().Min(0).Suffix("mi").Grouped(),
		panel.Select("Fuel type", "fuel_type", fuelOptions).Required().Filterable(),
		panel.Number("Seats", "seats").Required().Min(1).Max(9).HideFromIndex(),
		panel.Badge("Status", "status").Map(map[string]string{"available": "success", "out": "info", "maintenance": "warning"}).Filterable(),
		tags.Field[models.Car]("Features", "features", "features"),
		panel.Markdown("Notes", "notes"),
		media.Images[models.Car]("Photos", "photos").Accept("image/jpeg", "image/png"),
		media.File[models.Car]("Registration", "registration").Accept("application/pdf"),
		panel.DateTime("Updated", "updated_at"),
		panel.MorphMany("Unavailabilities", "unavailabilities", "unavailabilities", "unavailable"),
		activity.Field(),
	},
	Policy: panel.Policy[models.Car, models.User]{
		ViewAny: policies.ViewAnyCar(),
		Create:  policies.CreateCar(),
		View:    policies.ViewCar,
		Update:  policies.UpdateCar,
		Delete:  policies.DeleteCar,
	},
	Scope: carScope,
	Filters: []panel.Filter[models.Car, models.User]{
		panel.DateRangeFilter("available", "Available between", availableBetween),
		tags.Filter[models.Car, models.User]("feature", "Feature", "features"),
	},
	Lenses: []panel.Lens[models.Car, models.User]{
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
	Actions: []panel.Action[models.Car, models.User]{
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
	Title: func(car models.Car) string {
		return fmt.Sprintf("%d %s %s · %s", car.Year, car.Make, car.Model, car.LicensePlate)
	},
}

func carScope(ctx context.Context, as *models.User, query *model.Builder[models.Car]) (*model.Builder[models.Car], error) {
	return atCompanyLocations(ctx, as, query)
}

const carIsFree = `NOT EXISTS (
	SELECT 1 FROM unavailabilities
	WHERE unavailable_type = 'car' AND unavailable_id = cars.id AND datetime(starts_at) < datetime(?) AND datetime(ends_at) > datetime(?)
) AND NOT EXISTS (
	SELECT 1 FROM reservations
	WHERE car_id = cars.id AND status IN ('pending', 'active') AND datetime(starts_at) < datetime(?) AND datetime(ends_at) > datetime(?)
)`

const sqlTime = "2006-01-02 15:04:05"

func availableBetween(_ context.Context, _ *models.User, query *model.Builder[models.Car], from, to *date.Date) (*model.Builder[models.Car], error) {
	start := "0001-01-01 00:00:00"
	if from != nil {
		start = from.In(time.UTC).Format(sqlTime)
	}
	end := "9999-12-31 23:59:59"
	if to != nil {
		end = to.AddDays(1).In(time.UTC).Format(sqlTime)
	}

	return query.WhereRaw(carIsFree, end, start, end, start), nil
}

func highMileage(_ context.Context, _ *models.User, query *model.Builder[models.Car]) (*model.Builder[models.Car], error) {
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

func takeOutOfRotation(ctx context.Context, _ *models.User, car models.Car, input panel.Input) error {
	from := input.Date("from")
	until := input.Date("until")
	if until.Before(from) {
		var invalid validation.Errors
		invalid.Add("until", "The until date must be on or after the from date.")

		return &web.InputError{Fields: invalid}
	}

	return model.Create(ctx, &models.Unavailability{
		UnavailableType: "car",
		UnavailableID:   car.ID,
		StartsAt:        from.In(time.UTC),
		EndsAt:          until.AddDays(1).In(time.UTC),
		Reason:          input.Text("reason"),
	})
}
