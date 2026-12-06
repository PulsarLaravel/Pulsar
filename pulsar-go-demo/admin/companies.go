package admin

import (
	"context"

	"go.laravel.com/model"

	"panel.local/panel"
	"panel.local/panel/activity"
	"panel.local/panel/media"

	"app/models"
	"app/policies"
)

var Companies = panel.Resource[models.Company, models.User]{
	Key:   "companies",
	Label: "Companies",
	Group: "Customers",
	Icon:  "building-2",
	Name:  "Company",
	Fields: []panel.Field{
		panel.Text("Name", "name").Required().Max(120).Unique().Searchable(),
		panel.Text("Primary contact", "primary_contact").Max(120),
		panel.Text("Phone", "phone").Max(30).HideFromIndex(),
		panel.URL("Website", "website").Max(200).HideFromIndex(),
		media.Image[models.Company]("Logo", "logo").Accept("image/png", "image/jpeg").MaxSize(2 * 1024 * 1024),
		panel.DateTime("Updated", "updated_at"),
		panel.HasMany("Locations", "locations", "locations", "company_id"),
		panel.HasMany("Users", "users", "users", "company_id").Collapsed(),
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
