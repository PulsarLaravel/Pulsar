package feature_test

import (
	"context"
	"slices"
	"strconv"
	"strings"
	"sync"
	"testing"

	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"go.laravel.com/web"
	"panel.local/panel"

	"app/admin"
	"app/models"
)

type tagStore struct {
	mu   sync.Mutex
	tags map[int64][]any
}

func (store *tagStore) load(_ context.Context, company models.Company) ([]any, error) {
	store.mu.Lock()
	defer store.mu.Unlock()

	return store.tags[company.ID], nil
}

func (store *tagStore) save(_ context.Context, company models.Company, values []any) error {
	store.mu.Lock()
	defer store.mu.Unlock()
	store.tags[company.ID] = values

	return nil
}

func companyTags(context.Context) ([]panel.Option, error) {
	return []panel.Option{
		{Value: "airport", Label: "Airport", Group: "Service"},
		{Value: "chauffeur", Label: "Chauffeur", Group: "Service"},
		{Value: "net-30", Label: "Net 30", Group: "Billing"},
	}, nil
}

func taggedCompanies(store *tagStore) panel.Resource[models.Company, models.User] {
	companies := admin.Companies
	companies.Fields = append(slices.Clone(companies.Fields),
		panel.Checklist[models.Company]("Tags", "tags", companyTags, store.load, store.save),
		panel.Computed(panel.Text("Shout", "shout"), func(company models.Company) any { return company.Name + "!" }),
	)
	companies.Defaults = func(context.Context, *models.User) (map[string]any, error) {
		return map[string]any{"notes": "Added from the panel"}, nil
	}

	return companies
}

func clientWithCompanies(t *testing.T, store *tagStore) *laraveltest.Client {
	t.Helper()

	return clientWithPanel(t, func(options *panel.Options) {
		resources := slices.Clone(options.Resources)
		for index, definition := range resources {
			if definition.ResourceKey() == "companies" {
				resources[index] = taggedCompanies(store)
			}
		}
		options.Resources = resources
	})
}

func TestChecklistSavesAndLoads(t *testing.T) {
	store := &tagStore{tags: map[int64][]any{}}
	client := clientWithCompanies(t, store)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"tags": []string{"airport", "net-30"}}).AssertRedirect("/admin/resources/companies/1")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/companies/1")
	tags := toStrings(page.Props["record"].(map[string]any)["values"].(map[string]any)["tags"])
	if !slices.Equal(tags, []string{"airport", "net-30"}) {
		t.Fatalf("tags = %v, want airport and net-30", tags)
	}
	validatePageProps(t, "resource-detail", page.Props)
}

func TestChecklistRejectsValuesThatArentOptions(t *testing.T) {
	store := &tagStore{tags: map[int64][]any{}}
	client := clientWithCompanies(t, store)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"tags": []string{"airport", "yacht"}}).AssertUnprocessable().Body

	if !strings.Contains(body, "The selected tags is invalid.") {
		t.Fatalf("body = %s, want the selected message", body)
	}
	if len(store.tags[1]) != 0 {
		t.Fatalf("tags were saved: %v", store.tags[1])
	}
}

func TestComputedFieldShowsOnTheIndexAndIsntEditable(t *testing.T) {
	client := clientWithCompanies(t, &tagStore{tags: map[int64][]any{}})
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	rows := rowsOf(t, visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/companies"))
	if rows[0]["values"].(map[string]any)["shout"] != rows[0]["values"].(map[string]any)["name"].(string)+"!" {
		t.Fatalf("row = %v, want a computed shout", rows[0])
	}
	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"shout": "no"}).AssertUnprocessable()
}

func TestDefaultsApplyOnCreate(t *testing.T) {
	client := clientWithCompanies(t, &tagStore{tags: map[int64][]any{}})
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PostJSON("/admin/resources/companies", map[string]any{"name": "Hooli"})

	company, err := model.Query[models.Company]().WhereEq("name", "Hooli").First(client.Context())
	if err != nil || company.Notes != "Added from the panel" {
		t.Fatalf("company = %+v, %v; want the default notes", company, err)
	}
}

type teamList struct {
	mu    sync.Mutex
	teams []panel.Team
}

func (list *teamList) set(teams ...panel.Team) {
	list.mu.Lock()
	defer list.mu.Unlock()
	list.teams = teams
}

func (list *teamList) get(*web.Request) ([]panel.Team, error) {
	list.mu.Lock()
	defer list.mu.Unlock()

	return slices.Clone(list.teams), nil
}

func clientWithTeams(t *testing.T, list *teamList) *laraveltest.Client {
	t.Helper()

	return clientWithPanel(t, func(options *panel.Options) {
		options.Teams = list.get
		options.Share = func(r *web.Request) (map[string]any, error) {
			return map[string]any{"support_email": "help@fleet.test", "seen_team": panel.TeamID(r.Context())}, nil
		}
		resources := slices.Clone(options.Resources)
		for index, definition := range resources {
			if definition.ResourceKey() != "companies" {
				continue
			}
			companies := admin.Companies
			companies.Scope = func(ctx context.Context, _ *models.User, query *model.Builder[models.Company]) (*model.Builder[models.Company], error) {
				id, err := strconv.ParseInt(panel.TeamID(ctx), 10, 64)
				if err != nil {
					return query, nil
				}

				return query.WhereEq("id", id), nil
			}
			resources[index] = companies
		}
		options.Resources = resources
	})
}

func teamOf(page inertiaPage) map[string]any {
	team, _ := page.Props["team"].(map[string]any)

	return team
}

func TestTeamsDefaultToTheFirstAndScopeRequests(t *testing.T) {
	list := &teamList{}
	list.set(panel.Team{ID: "1", Label: "Acme"}, panel.Team{ID: "2", Label: "Globex"})
	client := clientWithTeams(t, list)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/companies")

	if teamOf(page)["current"].(map[string]any)["id"] != "1" || len(teamOf(page)["options"].([]any)) != 2 {
		t.Fatalf("team = %v, want Acme of two", teamOf(page))
	}
	if ids := rowIDsOf(rowsOf(t, page)); !slices.Equal(ids, []float64{1}) {
		t.Fatalf("rows = %v, want only company 1", ids)
	}
	validatePageProps(t, "resource-index", page.Props)
}

func TestSwitchingTeamsRedirectsHome(t *testing.T) {
	list := &teamList{}
	list.set(panel.Team{ID: "1", Label: "Acme"}, panel.Team{ID: "2", Label: "Globex"})
	client := clientWithTeams(t, list)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PostJSON("/admin/team", map[string]any{"team": "2"}).AssertRedirect("/admin")
	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/companies")

	if teamOf(page)["current"].(map[string]any)["id"] != "2" {
		t.Fatalf("team = %v, want Globex", teamOf(page))
	}
	if ids := rowIDsOf(rowsOf(t, page)); !slices.Equal(ids, []float64{2}) {
		t.Fatalf("rows = %v, want only company 2", ids)
	}
}

func TestSwitchingToATeamYouArentInIsInvalid(t *testing.T) {
	list := &teamList{}
	list.set(panel.Team{ID: "1", Label: "Acme"})
	client := clientWithTeams(t, list)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PostJSON("/admin/team", map[string]any{"team": "2"}).AssertUnprocessable().Body

	if !strings.Contains(body, "Choose one of your teams.") {
		t.Fatalf("body = %s, want the team message", body)
	}
}

func TestAStaleTeamFallsBackToTheFirst(t *testing.T) {
	list := &teamList{}
	list.set(panel.Team{ID: "1", Label: "Acme"}, panel.Team{ID: "2", Label: "Globex"})
	client := clientWithTeams(t, list)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PostJSON("/admin/team", map[string]any{"team": "2"})
	list.set(panel.Team{ID: "1", Label: "Acme"})

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin")

	if teamOf(page)["current"].(map[string]any)["id"] != "1" || page.Props["seen_team"] != "1" {
		t.Fatalf("team = %v, seen = %v; want Acme", teamOf(page), page.Props["seen_team"])
	}
}

func TestPanelWithoutTeamsSharesNull(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) {
		options.Teams = nil
		options.Gate = func(*web.Request) (bool, error) { return true, nil }
	})
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin")

	if team, present := page.Props["team"]; !present || team != nil {
		t.Fatalf("team = %v (present %v), want null", team, present)
	}
}

func TestActionGateHidesAndBlocksActions(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) {
		options.ActionGate = func(_ context.Context, resource, action string) (bool, error) {
			return !(resource == "reservations" && action == "check-in"), nil
		}
	})
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	detail := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/reservations/9")
	runnable := toStrings(detail.Props["record"].(map[string]any)["can"].(map[string]any)["actions"])
	if slices.Contains(runnable, "check-in") {
		t.Fatalf("runnable = %v, want check-in hidden", runnable)
	}
	client.ActingAs(&admin).PostJSON("/admin/resources/reservations/actions/check-in",
		map[string]any{"ids": []int64{9}, "odometer": 10, "fuel": 50}).AssertForbidden()
}

func rowIDsOf(rows []map[string]any) []float64 {
	ids := []float64{}
	for _, row := range rows {
		ids = append(ids, row["id"].(float64))
	}

	return ids
}
