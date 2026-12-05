package policies

import (
	"context"
	"strconv"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"panel.local/panel"
	"panel.local/panel/permission"

	"app/models"
)

const SystemTeam = "0"

func TeamCompany(ctx context.Context) (int64, bool) {
	team := panel.TeamID(ctx)
	if team == SystemTeam {
		return 0, false
	}
	company, err := strconv.ParseInt(team, 10, 64)
	if err != nil {
		return 0, true
	}

	return company, true
}

func allowed(name string) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		return permission.Allow(ctx, user, name)
	}
}

func inSystemTeam(name string) auth.Ability[models.User] {
	return func(ctx context.Context, user *models.User) error {
		if _, scoped := TeamCompany(ctx); scoped {
			return auth.Deny("Switch to All companies to do this.")
		}

		return permission.Allow(ctx, user, name)
	}
}

func manageCompany(ctx context.Context, companyID int64) error {
	company, scoped := TeamCompany(ctx)
	if scoped && company != companyID {
		return auth.DenyAsNotFound()
	}

	return nil
}

func manageLocation(ctx context.Context, locationID int64) error {
	if _, scoped := TeamCompany(ctx); !scoped {
		return nil
	}
	location, err := model.Find[models.Location](ctx, locationID)
	if err != nil {
		return err
	}

	return manageCompany(ctx, location.CompanyID)
}
