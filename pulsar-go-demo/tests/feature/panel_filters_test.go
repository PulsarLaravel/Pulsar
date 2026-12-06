package feature_test

import (
	"reflect"
	"slices"
	"testing"
	"time"

	"go.laravel.com/model"

	"app/models"
	"app/tests"
)

func filtersOf(t *testing.T, page inertiaPage) map[string]map[string]any {
	t.Helper()
	raw, ok := page.Props["filters"].([]any)
	if !ok {
		t.Fatalf("filters = %#v, want a list", page.Props["filters"])
	}
	filters := map[string]map[string]any{}
	for _, item := range raw {
		filter := item.(map[string]any)
		filters[filter["key"].(string)] = filter
	}

	return filters
}

func filterKeys(page inertiaPage) []string {
	keys := []string{}
	for _, item := range page.Props["filters"].([]any) {
		keys = append(keys, item.(map[string]any)["key"].(string))
	}

	return keys
}

func TestIndexListsFilters(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	page := visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/vehicles")

	if keys := filterKeys(page); !slices.Equal(keys, []string{"location_id", "fuel_type", "status", "available", "feature"}) {
		t.Fatalf("filter keys = %v", keys)
	}
	filters := filtersOf(t, page)
	wantKinds := map[string]string{"location_id": "select", "fuel_type": "select", "status": "select", "available": "date_range", "feature": "select"}
	for key, kind := range wantKinds {
		if filters[key]["kind"] != kind || filters[key]["value"] != nil {
			t.Fatalf("filter %s = %#v, want kind %s and no value", key, filters[key], kind)
		}
	}
	wantStatus := []any{
		map[string]any{"value": "available", "label": "Available"},
		map[string]any{"value": "maintenance", "label": "Maintenance"},
		map[string]any{"value": "out", "label": "Out"},
	}
	if got := filters["status"]["options"]; !reflect.DeepEqual(got, wantStatus) {
		t.Fatalf("status options = %#v", got)
	}
	wantLocations := []any{
		map[string]any{"value": float64(3), "label": "Acme JFK Garage"},
		map[string]any{"value": float64(2), "label": "Acme Loop Garage"},
		map[string]any{"value": float64(1), "label": "Acme O'Hare Garage"},
	}
	if got := filters["location_id"]["options"]; !reflect.DeepEqual(got, wantLocations) {
		t.Fatalf("location options = %#v", got)
	}
	if _, has := filters["available"]["options"]; has {
		t.Fatal("a date range filter has options")
	}
}

func TestFilterByStatus(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles?filter_status=maintenance")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{4}) {
		t.Fatalf("rows = %v, want only vehicle 4", ids)
	}
	if value := filtersOf(t, page)["status"]["value"]; value != "maintenance" {
		t.Fatalf("status value = %#v", value)
	}
}

func TestFilterByLocation(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	page := visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/vehicles?filter_location_id=3")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{5, 4}) {
		t.Fatalf("rows = %v, want vehicles 5 and 4", ids)
	}
	if value := filtersOf(t, page)["location_id"]["value"]; value != float64(3) {
		t.Fatalf("location value = %#v", value)
	}
}

func TestFilterByLocationOutsideScopeIsIgnored(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	page := visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/vehicles?filter_location_id=4")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{5, 4, 3, 2, 1}) {
		t.Fatalf("rows = %v, want every Acme vehicle", ids)
	}
	if value := filtersOf(t, page)["location_id"]["value"]; value != nil {
		t.Fatalf("location value = %#v, want nil", value)
	}
}

func TestBogusFilterValuesAreIgnored(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	page := visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/vehicles?filter_status=bogus&filter_available_from=12/01/2026&filter_available_to=2026-13-40&filter_nope=1&filter_location_id=abc")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{5, 4, 3, 2, 1}) {
		t.Fatalf("rows = %v, want every Acme vehicle", ids)
	}
	for key, filter := range filtersOf(t, page) {
		if filter["value"] != nil {
			t.Fatalf("filter %s value = %#v, want nil", key, filter["value"])
		}
	}
}

func TestAvailableBetweenExcludesBusyVehicles(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	as := client.ActingAs(&coordinator)

	busy := visitPanelPage(t, as, "/admin/resources/vehicles?filter_available_from=2026-12-07&filter_available_to=2026-12-08")
	if ids := rowIDs(busy.Props); !slices.Equal(ids, []float64{5, 3}) {
		t.Fatalf("rows = %v, want vehicles 5 and 3", ids)
	}
	want := map[string]any{"from": "2026-12-07", "to": "2026-12-08"}
	if value := filtersOf(t, busy)["available"]["value"]; !reflect.DeepEqual(value, want) {
		t.Fatalf("available value = %#v", value)
	}

	later := visitPanelPage(t, as, "/admin/resources/vehicles?filter_available_from=2026-12-20")
	if ids := rowIDs(later.Props); !slices.Contains(ids, 4) {
		t.Fatalf("rows = %v, want vehicle 4 free after the 20th", ids)
	}
	if value := filtersOf(t, later)["available"]["value"]; !reflect.DeepEqual(value, map[string]any{"from": "2026-12-20", "to": nil}) {
		t.Fatalf("available value = %#v", value)
	}
}

func TestDateTimeRangeIncludesWholeToDay(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/unavailabilities?filter_starts_at_from=2026-12-06&filter_starts_at_to=2026-12-07")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{4, 1}) {
		t.Fatalf("rows = %v, want unavailabilities 4 and 1", ids)
	}
}

func TestDateRangeOnADateColumn(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/drivers?filter_license_expiry_to=2028-04-30")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{6, 3, 1}) {
		t.Fatalf("rows = %v, want drivers 6, 3 and 1", ids)
	}
}

func TestDriversUnavailableThisWeek(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	tomorrow := time.Now().UTC().Add(24 * time.Hour).Truncate(time.Second)
	away := models.Unavailability{UnavailableType: "driver", UnavailableID: 1, StartsAt: tomorrow, EndsAt: tomorrow.Add(48 * time.Hour), Reason: "vacation"}
	if err := model.Create(client.Context(), &away); err != nil {
		t.Fatal(err)
	}

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/drivers?filter_unavailable=1")

	ids := rowIDs(page.Props)
	if !slices.Contains(ids, 1) || slices.Contains(ids, 3) {
		t.Fatalf("rows = %v, want driver 1 and not driver 3", ids)
	}
	if value := filtersOf(t, page)["unavailable"]["value"]; value != true {
		t.Fatalf("unavailable value = %#v", value)
	}

	ignored := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/drivers?filter_unavailable=yes")
	if value := filtersOf(t, ignored)["unavailable"]["value"]; value != nil {
		t.Fatalf("unavailable value = %#v, want nil for yes", value)
	}
}

func TestFiltersCombineWithSearch(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles?filter_status=available&search=BMW")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{8}) {
		t.Fatalf("rows = %v, want only the available BMW", ids)
	}
}

func TestFilterTotalsCountOnlyMatches(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles?filter_fuel_type=gas&page=1")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{11, 10, 6, 5, 2, 1}) {
		t.Fatalf("rows = %v, want the gas vehicles", ids)
	}
	if total := page.Props["pagination"].(map[string]any)["total"]; total != float64(6) {
		t.Fatalf("total = %v, want 6", total)
	}
}
