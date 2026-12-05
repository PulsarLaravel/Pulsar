package admin

import (
	"context"

	"go.laravel.com/model"

	"panel.local/panel"

	"app/models"
	"app/policies"
)

var Locations = panel.Resource[models.Location, models.User]{
	Key:   "locations",
	Label: "Locations",
	Name:  "Location",
	Fields: []panel.Field{
		panel.Text("Name", "name").Required().Max(120).Searchable(),
		panel.BelongsTo("Company", "company_id", "companies").Required(),
		panel.Text("Address", "address").Required().Max(200).HideFromIndex(),
		panel.Text("City", "city").Required().Max(80).Searchable(),
		panel.Text("Timezone", "timezone").Required().Max(64).HideFromIndex(),
		panel.Text("Phone", "phone").Max(30).HideFromIndex(),
		panel.DateTime("Updated", "updated_at"),
		panel.HasMany("Cars", "cars", "cars", "location_id"),
		panel.HasMany("Drivers", "drivers", "drivers", "location_id"),
	},
	Policy: panel.Policy[models.Location, models.User]{
		ViewAny: policies.ViewAnyLocation(),
		Create:  policies.CreateLocation(),
		View:    policies.ViewLocation,
		Update:  policies.UpdateLocation,
		Delete:  policies.DeleteLocation,
	},
	Scope: func(_ context.Context, as *models.User, query *model.Builder[models.Location]) (*model.Builder[models.Location], error) {
		if as.CompanyID == nil {
			return query, nil
		}

		return query.WhereEq("company_id", *as.CompanyID), nil
	},
	Title: func(location models.Location) string { return location.Name },
}

// atCompanyLocations limits a company admin to records stored at their company's locations.
// Super admins have no company and see everything.
func atCompanyLocations[M any](ctx context.Context, as *models.User, query *model.Builder[M]) (*model.Builder[M], error) {
	if as.CompanyID == nil {
		return query, nil
	}

	locations, err := companyLocations(ctx, *as.CompanyID)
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
