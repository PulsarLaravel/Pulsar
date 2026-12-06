package feature_test

import (
	"context"
	"fmt"
	"reflect"
	"strings"
	"sync/atomic"
	"testing"

	"go.laravel.com/db"
	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"panel.local/panel"

	"app/admin"
	"app/bootstrap"
	"app/models"
	"app/tests"
)

func TestVehicleIndexShowsLocationTitleAndLink(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles")

	for _, row := range rowsOf(t, page) {
		if row["id"] != float64(1) {
			continue
		}
		want := map[string]any{"id": float64(1), "title": "Acme O'Hare Garage", "href": "/admin/resources/locations/1"}
		if got := row["values"].(map[string]any)["location_id"]; !reflect.DeepEqual(got, want) {
			t.Fatalf("location_id = %#v, want %#v", got, want)
		}

		return
	}
	t.Fatal("vehicle 1 is not on the first page")
}

func TestBelongsToTitlesLoadInOneQuery(t *testing.T) {
	var counting atomic.Bool
	var locationQueries atomic.Int64
	options := bootstrap.Options()
	options.QueryListener = func(_ context.Context, query db.ExecutedQuery) {
		if counting.Load() && strings.Contains(query.SQL, "locations") {
			locationQueries.Add(1)
		}
	}
	client := tests.NewWith(t, options).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	for index := range 30 {
		vehicle := models.Vehicle{
			LocationID: int64(index%3 + 1), Year: 2024, Make: "Volvo", Model: "XC90",
			VIN:          fmt.Sprintf("BULK%013d", index),
			LicensePlate: fmt.Sprintf("BULK-%04d", index),
			FuelType:     "gas", Color: "#1e3a8a", Mileage: 1, Seats: 5, Status: "available",
		}
		if err := model.Create(client.Context(), &vehicle); err != nil {
			t.Fatal(err)
		}
	}

	counting.Store(true)
	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles")
	counting.Store(false)

	if got := len(rowsOf(t, page)); got != 25 {
		t.Fatalf("rows = %d, want 25", got)
	}
	if got := locationQueries.Load(); got != 2 {
		t.Fatalf("location queries = %d for 25 rows, want 2: the row titles and the Location filter's options", got)
	}
}

func TestVehicleFormOffersOnlyTheCoordinatorsLocations(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	page := visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/vehicles/new")

	var labels []string
	for _, raw := range page.Props["fields"].([]any) {
		field := raw.(map[string]any)
		if field["attribute"] != "location_id" {
			continue
		}
		if field["component"] != "belongs_to" || field["resource"] != "locations" {
			t.Fatalf("location field = %v, want a belongs_to on locations", field)
		}
		for _, option := range field["options"].([]any) {
			labels = append(labels, option.(map[string]any)["label"].(string))
		}
	}
	want := []string{"Acme JFK Garage", "Acme Loop Garage", "Acme O'Hare Garage"}
	if !reflect.DeepEqual(labels, want) {
		t.Fatalf("options = %v, want %v", labels, want)
	}
}

func TestStoreRefusesALocationOutsideScope(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&coordinator).PostJSON("/admin/resources/vehicles", newVehicle("VOLVO000000000101", "NEW-0101", globexLocation)).AssertUnprocessable().Body
	expectInvalid(t, body, "location_id", "The selected location is invalid.")

	body = client.ActingAs(&admin).PostJSON("/admin/resources/vehicles", newVehicle("VOLVO000000000102", "NEW-0102", 999)).AssertUnprocessable().Body
	expectInvalid(t, body, "location_id", "The selected location is invalid.")
}

func TestLocationDetailShowsItsCompany(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/locations/1")

	record := page.Props["record"].(map[string]any)
	want := map[string]any{"id": float64(1), "title": "Acme Holdings", "href": "/admin/resources/companies/1"}
	if record["title"] != "Acme O'Hare Garage" || !reflect.DeepEqual(record["values"].(map[string]any)["company_id"], want) {
		t.Fatalf("record = %v", record)
	}
}

func TestCompanyAdminSeesOnlyTheirCompany(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	client.ActingAs(&coordinator).Get("/admin/resources/companies/2").AssertNotFound()
	client.ActingAs(&coordinator).Get("/admin/resources/companies/1").AssertOK()
	client.ActingAs(&coordinator).Get("/admin/resources/locations/4").AssertNotFound()
}

func TestOnlySuperAdminsCreateLocations(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&coordinator).Get("/admin/resources/locations/new").AssertForbidden()
	client.ActingAs(&admin).Get("/admin/resources/locations/new").AssertOK()
}

func clientWithLocations(t *testing.T, locations panel.Resource[models.Location, models.User]) *laraveltest.Client {
	t.Helper()
	options := bootstrap.Options()
	options.Packages = bootstrap.Packages(func(panelOptions *panel.Options) {
		replace(panelOptions, locations)
	})

	return tests.NewWith(t, options).Seed("fleet")
}

func TestRelatedRecordOutsideScopeShowsOnlyItsID(t *testing.T) {
	locations := admin.Locations
	locations.Scope = func(_ context.Context, _ *models.User, query *model.Builder[models.Location]) (*model.Builder[models.Location], error) {
		return query.WhereRaw("id <> ?", 1), nil
	}
	client := clientWithLocations(t, locations)
	superAdmin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&superAdmin), "/admin/resources/vehicles/1")

	want := map[string]any{"id": float64(1), "title": nil, "href": nil}
	if got := page.Props["record"].(map[string]any)["values"].(map[string]any)["location_id"]; !reflect.DeepEqual(got, want) {
		t.Fatalf("location_id = %#v, want %#v", got, want)
	}
}

func TestRelatedRecordTheViewerCannotOpenHasNoLink(t *testing.T) {
	locations := admin.Locations
	locations.Policy.View = nil
	client := clientWithLocations(t, locations)
	superAdmin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&superAdmin), "/admin/resources/vehicles/1")

	want := map[string]any{"id": float64(1), "title": "Acme O'Hare Garage", "href": nil}
	if got := page.Props["record"].(map[string]any)["values"].(map[string]any)["location_id"]; !reflect.DeepEqual(got, want) {
		t.Fatalf("location_id = %#v, want %#v", got, want)
	}
}

func replace(options *panel.Options, changed panel.ResourceDefinition) {
	for index, definition := range options.Resources {
		if definition.ResourceKey() == changed.ResourceKey() {
			options.Resources[index] = changed
		}
	}
}
