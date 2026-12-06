package policies

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"app/models"
)

func ViewAnyLocation() auth.Ability[models.User] {
	return allowed("view locations")
}

func CreateLocation() auth.Ability[models.User] {
	return inSystemTeam("create locations")
}

func ViewLocation(location *models.Location) auth.Ability[models.User] {
	return ofCompany(location.CompanyID, "view locations")
}

func UpdateLocation(location *models.Location) auth.Ability[models.User] {
	return ofCompany(location.CompanyID, "update locations")
}

func DeleteLocation(location *models.Location) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		if err := ofCompany(location.CompanyID, "delete locations")(ctx, user); err != nil {
			return err
		}
		stocked, err := model.Query[models.Vehicle]().WhereEq("location_id", location.ID).Exists(ctx)
		if err != nil {
			return err
		}
		staffed, err := model.Query[models.Driver]().WhereEq("location_id", location.ID).Exists(ctx)
		if err != nil {
			return err
		}
		if stocked || staffed {
			return auth.Deny("This location still has vehicles or drivers and can't be deleted.")
		}

		return nil
	}
}
