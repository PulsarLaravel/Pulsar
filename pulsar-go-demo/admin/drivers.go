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
		panel.Select("Location", "location_id", locationOptions).Required(),
		panel.Text("Phone", "phone").Max(30).HideFromIndex(),
		panel.Text("Email", "email").Max(120).Searchable(),
		panel.Text("License number", "license_number").Required().Max(20).Unique().Searchable().Messages(map[string]string{
			"unique": "That license is already on file for another driver.",
		}),
		panel.Date("License expiry", "license_expiry").Required(),
		panel.Text("Status", "status").HideFromForm(),
		panel.DateTime("Updated", "updated_at"),
	},
	Policy: panel.Policy[models.Driver, models.User]{
		ViewAny: policies.ViewAnyDriver(),
		Create:  policies.CreateDriver(),
		View:    policies.ViewDriver,
		Update:  policies.UpdateDriver,
		Delete:  policies.DeleteDriver,
	},
	Scope: driverScope,
}

func driverScope(ctx context.Context, as *models.User, query *model.Builder[models.Driver]) (*model.Builder[models.Driver], error) {
	return atCompanyLocations(ctx, as, query)
}
