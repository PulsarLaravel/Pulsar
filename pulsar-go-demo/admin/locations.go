package admin

import (
	"context"

	"go.laravel.com/auth"
	"go.laravel.com/model"

	"panel.local/panel"

	"app/models"
)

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

func locationOptions(ctx context.Context) ([]panel.Option, error) {
	var locations []models.Location
	var err error
	if user := auth.User[models.User](ctx); user != nil && user.CompanyID != nil {
		locations, err = companyLocations(ctx, *user.CompanyID)
	} else {
		locations, err = model.Query[models.Location]().OrderBy("name").Get(ctx)
	}
	if err != nil {
		return nil, err
	}

	options := make([]panel.Option, 0, len(locations))
	for _, location := range locations {
		options = append(options, panel.Option{Value: location.ID, Label: location.Name})
	}

	return options, nil
}

func companyLocations(ctx context.Context, companyID int64) ([]models.Location, error) {
	return model.Query[models.Location]().WhereEq("company_id", companyID).OrderBy("name").Get(ctx)
}
