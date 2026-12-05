package policies

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"app/models"
)

func ViewAnyLocation() auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return auth.Allow(user.IsAdmin)
	}
}

func CreateLocation() auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return auth.Allow(superAdmin(user))
	}
}

func ViewLocation(location *models.Location) auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return manageCompany(user, location.CompanyID)
	}
}

func UpdateLocation(location *models.Location) auth.Ability[models.User] {
	return func(_ context.Context, user *models.User) error {
		return manageCompany(user, location.CompanyID)
	}
}

func DeleteLocation(location *models.Location) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		if err := manageCompany(user, location.CompanyID); err != nil {
			return err
		}
		stocked, err := model.Query[models.Car]().WhereEq("location_id", location.ID).Exists(ctx)
		if err != nil {
			return err
		}
		staffed, err := model.Query[models.Driver]().WhereEq("location_id", location.ID).Exists(ctx)
		if err != nil {
			return err
		}
		if stocked || staffed {
			return auth.Deny("This location still has cars or drivers and can't be deleted.")
		}

		return nil
	}
}
