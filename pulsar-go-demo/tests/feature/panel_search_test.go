package feature_test

import (
	"context"
	"encoding/json"
	"slices"
	"testing"

	"go.laravel.com/auth"
	"go.laravel.com/db"
	"go.laravel.com/laraveltest"
	"panel.local/panel"

	"app/admin"
	"app/models"
	"app/policies"
)

type searchGroup struct {
	Resource struct {
		Key   string `json:"key"`
		Label string `json:"label"`
	} `json:"resource"`
	Results []struct {
		ID    int64  `json:"id"`
		Title string `json:"title"`
		Href  string `json:"href"`
	} `json:"results"`
}

func searchFor(t *testing.T, client *laraveltest.Client, user *models.User, query string) []searchGroup {
	t.Helper()
	response := client.ActingAs(user).Get("/admin/search?q=" + query).AssertOK()
	var answer struct {
		Query  string        `json:"query"`
		Groups []searchGroup `json:"groups"`
	}
	if err := json.Unmarshal([]byte(response.Body), &answer); err != nil {
		t.Fatal(err)
	}

	return answer.Groups
}

func groupKeys(groups []searchGroup) []string {
	keys := []string{}
	for _, group := range groups {
		keys = append(keys, group.Resource.Key)
	}

	return keys
}

func groupIDs(groups []searchGroup, key string) []int64 {
	for _, group := range groups {
		if group.Resource.Key != key {
			continue
		}
		ids := []int64{}
		for _, result := range group.Results {
			ids = append(ids, result.ID)
		}

		return ids
	}

	return nil
}

func listedIDs(t *testing.T, client *laraveltest.Client, user *models.User, path string) []int64 {
	t.Helper()
	ids := []int64{}
	for _, row := range rowsOf(t, visitPanelPage(t, client.ActingAs(user), path)) {
		ids = append(ids, int64(row["id"].(float64)))
	}

	return ids
}

func TestGlobalSearchGroupsUpToFiveResultsPerResource(t *testing.T) {
	client := clientWithPanel(t, func(*panel.Options) {})
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	groups := searchFor(t, client, &admin, "FLT-000")

	listed := listedIDs(t, client, &admin, "/admin/resources/vehicles?search=FLT-000")
	if !slices.Equal(groupKeys(groups), []string{"vehicles"}) || !slices.Equal(groupIDs(groups, "vehicles"), listed[:5]) {
		t.Fatalf("groups = %+v, want vehicles %v", groups, listed[:5])
	}
	first := groups[0]
	if first.Resource.Label != "Vehicles" || first.Results[0].Href != "/admin/resources/vehicles/9" || first.Results[0].Title == "" {
		t.Fatalf("first = %+v", first)
	}
}

func TestGlobalSearchSpansResourcesInNavigationOrder(t *testing.T) {
	client := clientWithPanel(t, func(*panel.Options) {})
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	groups := searchFor(t, client, &admin, "acme")

	keys := groupKeys(groups)
	if len(keys) < 2 || !slices.Contains(keys, "companies") || !slices.Contains(keys, "locations") {
		t.Fatalf("keys = %v", keys)
	}
	if slices.Index(keys, "companies") > slices.Index(keys, "locations") {
		t.Fatalf("keys = %v, want navigation order", keys)
	}
}

func TestGlobalSearchKeepsToTheScope(t *testing.T) {
	client := clientWithPanel(t, func(*panel.Options) {})
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	groups := searchFor(t, client, &coordinator, "FLT")

	listed := listedIDs(t, client, &coordinator, "/admin/resources/vehicles?search=FLT")
	want := listed[:min(5, len(listed))]
	if !slices.Equal(groupIDs(groups, "vehicles"), want) {
		t.Fatalf("vehicles = %v, want %v", groupIDs(groups, "vehicles"), want)
	}
}

func TestGlobalSearchLeavesOutRecordsTheViewPolicyRefuses(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) {
		resources := slices.Clone(options.Resources)
		for index, definition := range resources {
			if definition.ResourceKey() != "vehicles" {
				continue
			}
			vehicles := admin.Vehicles
			vehicles.Policy.View = func(vehicle *models.Vehicle) auth.Ability[models.User] {
				if vehicle.ID == 9 || vehicle.ID == 8 {
					return func(context.Context, *models.User) error { return auth.Deny("hidden") }
				}

				return policies.ViewVehicle(vehicle)
			}
			resources[index] = vehicles
		}
		options.Resources = resources
	})
	user := fleetUser(t, client.Context(), "admin@fleet.test")

	ids := groupIDs(searchFor(t, client, &user, "FLT-000"), "vehicles")

	if !slices.Equal(ids, []int64{7, 6, 5, 4, 3}) {
		t.Fatalf("ids = %v, want five visible vehicles", ids)
	}
}

func TestGlobalSearchCanBeTurnedOffPerResource(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) {
		resources := slices.Clone(options.Resources)
		for index, definition := range resources {
			if definition.ResourceKey() == "vehicles" {
				vehicles := admin.Vehicles
				vehicles.HideFromGlobalSearch = true
				resources[index] = vehicles
			}
		}
		options.Resources = resources
	})
	user := fleetUser(t, client.Context(), "admin@fleet.test")

	if keys := groupKeys(searchFor(t, client, &user, "FLT")); slices.Contains(keys, "vehicles") {
		t.Fatalf("keys = %v", keys)
	}
}

func TestGlobalSearchNeedsTwoCharactersAndTreatsWildcardsLiterally(t *testing.T) {
	client := clientWithPanel(t, func(*panel.Options) {})
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	short := searchFor(t, client, &admin, "F")
	wild := searchFor(t, client, &admin, "%25%25")

	if len(short) != 0 || len(wild) != 0 {
		t.Fatalf("short = %v, wild = %v", short, wild)
	}
}

// reservedOrder lives in a table named with a reserved word, so a search
// condition that names its table unquoted is a syntax error.
type reservedOrder struct {
	ID   int64
	Name string
}

func (reservedOrder) TableName() string { return "order" }

func allowAll(context.Context, *models.User) error { return nil }

func TestSearchQuotesAReservedTableName(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) {
		options.Resources = append(options.Resources, panel.Resource[reservedOrder, models.User]{
			Key: "orders", Label: "Orders", Name: "Order",
			Fields: []panel.Field{panel.Text("Name", "name").Searchable()},
			Policy: panel.Policy[reservedOrder, models.User]{
				ViewAny: allowAll,
				View:    func(*reservedOrder) auth.Ability[models.User] { return allowAll },
			},
		})
	})
	ctx := client.Context()
	if _, err := db.Exec(ctx, `create table "order" (id integer primary key, name text not null)`); err != nil {
		t.Fatal(err)
	}
	if _, err := db.Exec(ctx, `insert into "order" (id, name) values (1, 'Alpha'), (2, 'Beta'), (3, 'Alphabet')`); err != nil {
		t.Fatal(err)
	}
	admin := fleetUser(t, ctx, "admin@fleet.test")

	if ids := listedIDs(t, client, &admin, "/admin/resources/orders?search=alpha"); !slices.Equal(ids, []int64{3, 1}) {
		t.Errorf("index search = %v, want [3 1]", ids)
	}
	if ids := groupIDs(searchFor(t, client, &admin, "alpha"), "orders"); !slices.Equal(ids, []int64{3, 1}) {
		t.Errorf("global search = %v, want [3 1]", ids)
	}
}
