package admin

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"panel.local/panel"
	"panel.local/panel/permission"

	"app/models"
	"app/policies"
)

var Users = panel.Resource[models.User, models.User]{
	Key:   "users",
	Label: "Users",
	Group: "Customers",
	Icon:  "users",
	Name:  "User",
	Fields: []panel.Field{
		panel.Text("Name", "name").Required().Max(120).Searchable(),
		panel.Text("Email", "email").Required().Max(191).Unique().Searchable(),
		panel.BelongsTo("Company", "company_id", "companies").Parent(),
		panel.Text("Title", "title").Max(120).Sortable(false),
		panel.Markdown("Preferences", "preferences"),
		permission.RolesField[models.User, models.User](Permissions),
	},
	Policy: panel.Policy[models.User, models.User]{
		ViewAny: func(ctx context.Context, user *models.User) error {
			return permission.Allow(ctx, user, "view users")
		},
		View:   inUserCompany("view users"),
		Update: inUserCompany("update users"),
	},
	Scope: func(ctx context.Context, _ *models.User, query *model.Builder[models.User]) (*model.Builder[models.User], error) {
		company, scoped := policies.TeamCompany(ctx)
		if !scoped {
			return query, nil
		}

		return query.WhereEq("company_id", company), nil
	},
	Title: func(user models.User) string { return user.Name },
}

func inUserCompany(name string) func(*models.User) auth.Ability[models.User] {
	return func(record *models.User) auth.Ability[models.User] {
		return func(ctx context.Context, user *models.User) error {
			company, scoped := policies.TeamCompany(ctx)
			if scoped && (record.CompanyID == nil || *record.CompanyID != company) {
				return auth.DenyAsNotFound()
			}

			return permission.Allow(ctx, user, name)
		}
	}
}
