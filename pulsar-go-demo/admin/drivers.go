package admin

import (
	"context"

	"go.laravel.com/model"

	"panel.local/panel"

	"app/models"
	"app/policies"
)

var Drivers = panel.Resource[models.Driver, models.User]{
	Key:   "drivers",
	Label: "Drivers",
	Name:  "Driver",
	Fields: []panel.Field{
		panel.Text("Name", "name").Required().Max(80).Searchable(),
		panel.BelongsTo("Location", "location_id", "locations").Required(),
		panel.Text("Phone", "phone").Max(30).HideFromIndex(),
		panel.Text("Email", "email").Max(120).Searchable(),
		panel.Text("License number", "license_number").Required().Max(20).Unique().Searchable().Messages(map[string]string{
			"unique": "That license is already on file for another driver.",
		}),
		panel.Date("License expiry", "license_expiry").Required(),
		panel.Decimal("Rating", "rating").Places(2).MinDecimal("0").MaxDecimal("5"),
		panel.Badge("Status", "status").Map(map[string]string{"active": "success", "inactive": "neutral"}),
		panel.DateTime("Updated", "updated_at"),
		panel.MorphMany("Unavailabilities", "unavailabilities", "unavailabilities", "unavailable"),
	},
	Policy: panel.Policy[models.Driver, models.User]{
		ViewAny: policies.ViewAnyDriver(),
		Create:  policies.CreateDriver(),
		View:    policies.ViewDriver,
		Update:  policies.UpdateDriver,
		Delete:  policies.DeleteDriver,
	},
	Scope: driverScope,
	Title: func(driver models.Driver) string { return driver.Name },
}

func driverScope(ctx context.Context, as *models.User, query *model.Builder[models.Driver]) (*model.Builder[models.Driver], error) {
	return atCompanyLocations(ctx, as, query)
}
