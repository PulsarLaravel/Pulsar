package admin

import (
	"errors"
	"slices"
	"strconv"

	spatie "github.com/spatie/laravel-permission-go"
	"go.laravel.com/model"
	"go.laravel.com/web"

	"panel.local/panel"

	"app/models"
	"app/policies"
)

func Teams(r *web.Request) ([]panel.Team, error) {
	ctx := r.Context()
	subject, err := spatie.For(ctx, models.CurrentUser(ctx))
	if err != nil {
		return nil, err
	}
	superAdmin, err := subject.HasRole(spatie.WithTeam(ctx, policies.SystemTeam), spatie.Name("super-admin"))
	if err != nil && !errors.Is(err, spatie.ErrNotFound) {
		return nil, err
	}
	held, err := subject.TeamIDs(ctx)
	if err != nil {
		return nil, err
	}

	teams := []panel.Team{}
	if superAdmin || slices.Contains(held, policies.SystemTeam) {
		teams = append(teams, panel.Team{ID: policies.SystemTeam, Label: "All companies"})
	}
	companies := model.Query[models.Company]().OrderBy("name")
	if !superAdmin {
		ids := []int64{}
		for _, team := range held {
			id, err := strconv.ParseInt(team, 10, 64)
			if err == nil && id > 0 {
				ids = append(ids, id)
			}
		}
		companies = companies.WhereIn("id", ids)
	}
	found, err := companies.Get(ctx)
	if err != nil {
		return nil, err
	}
	for _, company := range found {
		teams = append(teams, panel.Team{ID: strconv.FormatInt(company.ID, 10), Label: company.Name})
	}

	return teams, nil
}
