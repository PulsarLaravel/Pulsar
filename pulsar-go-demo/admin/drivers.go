package admin

import (
	"context"
	"time"

	"go.laravel.com/date"
	"go.laravel.com/model"

	"panel.local/panel"
	"panel.local/panel/activity"
	"panel.local/panel/tags"

	"app/models"
	"app/policies"
)

var Drivers = panel.Resource[models.Driver, models.User]{
	Key:   "drivers",
	Label: "Drivers",
	Group: "Fleet",
	Icon:  "user-round",
	Name:  "Driver",
	Fields: []panel.Field{
		panel.Text("Name", "name").Required().Max(80).Searchable(),
		panel.BelongsTo("Location", "location_id", "locations").Required().Filterable().Parent(),
		panel.Text("Phone", "phone").Max(30).HideFromIndex(),
		panel.Text("Email", "email").Max(120).Searchable(),
		panel.Text("License number", "license_number").Required().Max(20).Unique().Searchable().Messages(map[string]string{
			"unique": "That license is already on file for another driver.",
		}),
		panel.Date("License expiry", "license_expiry").Required().Filterable(),
		panel.Decimal("Rating", "rating").Places(2).MinDecimal("0").MaxDecimal("5"),
		panel.Badge("Status", "status").Map(map[string]string{"active": "success", "inactive": "neutral"}).Filterable(),
		panel.DateTime("Updated", "updated_at"),
		panel.HasMany("Reservations", "reservations", "reservations", "driver_id"),
		panel.MorphMany("Unavailabilities", "unavailabilities", "unavailabilities", "unavailable"),
		tags.Field[models.Driver]("Languages", "languages", "languages"),
		activity.Field(),
	},
	Policy: panel.Policy[models.Driver, models.User]{
		ViewAny: policies.ViewAnyDriver(),
		Create:  policies.CreateDriver(),
		View:    policies.ViewDriver,
		Update:  policies.UpdateDriver,
		Delete:  policies.DeleteDriver,
	},
	Scope: driverScope,
	Filters: []panel.Filter[models.Driver, models.User]{
		panel.BooleanFilter("unavailable", "Unavailable this week", unavailableThisWeek),
	},
	Lenses: []panel.Lens[models.Driver, models.User]{
		{Key: "licenses-expiring", Label: "Licenses expiring in 60 days", Query: licensesExpiring, OrderBy: []panel.Order{panel.Asc("license_expiry")}},
	},
	Title: func(driver models.Driver) string { return driver.Name },
}

func driverScope(ctx context.Context, as *models.User, query *model.Builder[models.Driver]) (*model.Builder[models.Driver], error) {
	return atCompanyLocations(ctx, as, query)
}

const driverIsAway = `EXISTS (
	SELECT 1 FROM unavailabilities
	WHERE unavailable_type = 'driver' AND unavailable_id = drivers.id AND datetime(starts_at) < datetime(?) AND datetime(ends_at) > datetime(?)
)`

func unavailableThisWeek(ctx context.Context, _ *models.User, query *model.Builder[models.Driver]) (*model.Builder[models.Driver], error) {
	now := date.Now(ctx).UTC()

	return query.WhereRaw(driverIsAway, now.Add(7*24*time.Hour).Format(sqlTime), now.Format(sqlTime)), nil
}

func licensesExpiring(ctx context.Context, _ *models.User, query *model.Builder[models.Driver]) (*model.Builder[models.Driver], error) {
	today := date.Today(ctx)

	return query.WhereGe("license_expiry", today.String()).WhereLe("license_expiry", today.AddDays(60).String()), nil
}
