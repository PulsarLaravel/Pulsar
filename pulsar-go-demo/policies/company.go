package policies

import (
	"context"

	"go.laravel.com/auth"

	"panel.local/panel/permission"

	"app/models"
)

func ViewAnyCompany() auth.Ability[models.User] {
	return allowed("view companies")
}

func CreateCompany() auth.Ability[models.User] {
	return inSystemTeam("create companies")
}

func ViewCompany(company *models.Company) auth.Ability[models.User] {
	return ofCompany(company.ID, "view companies")
}

func UpdateCompany(company *models.Company) auth.Ability[models.User] {
	return ofCompany(company.ID, "update companies")
}

func DeleteCompany(*models.Company) auth.Ability[models.User] {
	return inSystemTeam("delete companies")
}

func ofCompany(companyID int64, name string) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		if err := manageCompany(ctx, companyID); err != nil {
			return err
		}

		return permission.Allow(ctx, user, name)
	}
}
