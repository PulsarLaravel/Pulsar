package admin

import (
	"context"

	"go.laravel.com/model"

	"panel.local/panel"

	"app/models"
	"app/policies"
)

var Cars = panel.Resource[models.Car, models.User]{
	Key:   "cars",
	Label: "Cars",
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
		panel.Select("Location", "location_id", locationOptions).Required(),
		panel.Text("Color", "color").Max(30).HideFromIndex(),
		panel.Number("Mileage", "mileage").Required().Min(0).Suffix("mi").Grouped(),
		panel.Select("Fuel type", "fuel_type", fuelOptions).Required(),
		panel.Number("Seats", "seats").Required().Min(1).Max(9).HideFromIndex(),
		panel.Text("Status", "status").HideFromForm(),
		panel.DateTime("Updated", "updated_at"),
	},
	Policy: panel.Policy[models.Car, models.User]{
		ViewAny: policies.ViewAnyCar(),
		Create:  policies.CreateCar(),
		View:    policies.ViewCar,
		Update:  policies.UpdateCar,
		Delete:  policies.DeleteCar,
	},
	Scope: carScope,
}

func carScope(ctx context.Context, as *models.User, query *model.Builder[models.Car]) (*model.Builder[models.Car], error) {
	return atCompanyLocations(ctx, as, query)
}

func fuelOptions(context.Context) ([]panel.Option, error) {
	return []panel.Option{
		{Value: "gas", Label: "Gas"},
		{Value: "diesel", Label: "Diesel"},
		{Value: "hybrid", Label: "Hybrid"},
		{Value: "ev", Label: "EV"},
	}, nil
}
