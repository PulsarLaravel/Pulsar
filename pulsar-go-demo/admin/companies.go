package admin

import (
	"context"

	"go.laravel.com/model"

	"panel.local/panel"
	"panel.local/panel/activity"

	"app/models"
	"app/policies"
)

var Companies = panel.Resource[models.Company, models.User]{
	Key:   "companies",
	Label: "Companies",
	Name:  "Company",
	Fields: []panel.Field{
		panel.Text("Name", "name").Required().Max(120).Unique().Searchable(),
		panel.Text("Primary contact", "primary_contact").Max(120),
		panel.Text("Phone", "phone").Max(30).HideFromIndex(),
		panel.Text("Website", "website").Max(200).HideFromIndex(),
		panel.DateTime("Updated", "updated_at"),
		panel.HasMany("Locations", "locations", "locations", "company_id"),
		activity.Field(),
	},
	Policy: panel.Policy[models.Company, models.User]{
		ViewAny: policies.ViewAnyCompany(),
		Create:  policies.CreateCompany(),
		View:    policies.ViewCompany,
		Update:  policies.UpdateCompany,
		Delete:  policies.DeleteCompany,
	},
	Scope: func(ctx context.Context, _ *models.User, query *model.Builder[models.Company]) (*model.Builder[models.Company], error) {
		company, scoped := policies.TeamCompany(ctx)
		if !scoped {
			return query, nil
		}

		return query.WhereEq("id", company), nil
	},
	Title: func(company models.Company) string { return company.Name },
}
