package admin

import (
	"context"
	"time"

	"go.laravel.com/model"

	"panel.local/panel"
	"panel.local/panel/activity"
	"panel.local/panel/translatable"

	"app/fleet"
	"app/models"
	"app/policies"
)

var Locations = panel.Resource[models.Location, models.User]{
	Key:   "locations",
	Label: "Locations",
	Group: "Fleet",
	Icon:  "map-pin",
	Name:  "Location",
	Fields: []panel.Field{
		panel.Text("Name", "name").Required().Max(120).Searchable(),
		panel.BelongsTo("Company", "company_id", "companies").Required().Parent(),
		panel.Text("Address", "address").Required().Max(200).HideFromIndex(),
		panel.Text("City", "city").Required().Max(80).Searchable(),
		panel.Text("Timezone", "timezone").Required().Max(64).HideFromIndex().Rule(knownTimezone),
		panel.Text("Phone", "phone").Max(30).HideFromIndex(),
		translatable.Markdown[models.Location]("Pickup instructions", "pickup_instructions").Locales("en", "fr").Max(500).HideFromIndex(),
		panel.ComputedContext(panel.Text("Opening hours", "opening_hours").HideFromIndex(), func(_ context.Context, location models.Location) (any, error) {
			return fleet.HoursSummary(location)
		}),
		panel.DateTime("Updated", "updated_at"),
		panel.HasMany("Vehicles", "vehicles", "vehicles", "location_id"),
		panel.HasMany("Drivers", "drivers", "drivers", "location_id"),
		activity.Field(),
	},
	Policy: panel.Policy[models.Location, models.User]{
		ViewAny: policies.ViewAnyLocation(),
		Create:  policies.CreateLocation(),
		View:    policies.ViewLocation,
		Update:  policies.UpdateLocation,
		Delete:  policies.DeleteLocation,
	},
	Scope: func(ctx context.Context, _ *models.User, query *model.Builder[models.Location]) (*model.Builder[models.Location], error) {
		company, scoped := policies.TeamCompany(ctx)
		if !scoped {
			return query, nil
		}

		return query.WhereEq("company_id", company), nil
	},
	Title: func(location models.Location) string { return location.Name },
}

func atCompanyLocations[M any](ctx context.Context, _ *models.User, query *model.Builder[M]) (*model.Builder[M], error) {
	company, scoped := policies.TeamCompany(ctx)
	if !scoped {
		return query, nil
	}

	locations, err := companyLocations(ctx, company)
	if err != nil {
		return nil, err
	}
	ids := make([]int64, 0, len(locations))
	for _, location := range locations {
		ids = append(ids, location.ID)
	}

	return query.WhereIn("location_id", ids), nil
}

func companyLocations(ctx context.Context, companyID int64) ([]models.Location, error) {
	return model.Query[models.Location]().WhereEq("company_id", companyID).OrderBy("name").Get(ctx)
}

func knownTimezone(value any) string {
	name, _ := value.(string)
	if _, err := time.LoadLocation(name); err != nil || name == "" || name == "Local" {
		return "The timezone field must be a valid timezone."
	}

	return ""
}
