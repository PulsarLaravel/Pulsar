package policies

import (
	"context"

	"go.laravel.com/auth"

	"app/models"
)

func ViewAnyCompany() auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return auth.Allow(user.IsAdmin)
	}
}

func CreateCompany() auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return auth.Allow(superAdmin(user))
	}
}

func ViewCompany(company *models.Company) auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return manageCompany(user, company.ID)
	}
}

func UpdateCompany(company *models.Company) auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return manageCompany(user, company.ID)
	}
}

func DeleteCompany(*models.Company) auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return auth.Allow(superAdmin(user))
	}
}

func superAdmin(user *models.User) bool {
	return user.IsAdmin && user.CompanyID == nil
}

func manageCompany(user *models.User, companyID int64) error {
	if superAdmin(user) {
		return nil
	}
	if !user.IsAdmin || user.CompanyID == nil || *user.CompanyID != companyID {
		return auth.DenyAsNotFound()
	}

	return nil
}
