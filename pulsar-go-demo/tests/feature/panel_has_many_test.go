package feature_test

import (
	"encoding/json"
	"fmt"
	"net/http"
	"slices"
	"testing"

	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"panel.local/panel"

	"app/models"
	"app/tests"
)

type deferredPage struct {
	Props         map[string]any      `json:"props"`
	DeferredProps map[string][]string `json:"deferredProps"`
}

func relationOf(t *testing.T, client *laraveltest.Client, path, relation string) map[string]any {
	t.Helper()
	response := client.
		WithHeader("X-Inertia", "true").
		WithHeader("X-Inertia-Version", panel.AssetVersion()).
		WithHeader("X-Inertia-Partial-Data", "relations."+relation).
		WithHeader("X-Inertia-Partial-Component", "Panel/ResourceDetail").
		Get(path)
	if response.Status != http.StatusOK {
		t.Fatalf("%s for relation %s answered %d", path, relation, response.Status)
	}
	var page deferredPage
	if err := json.Unmarshal([]byte(response.Body), &page); err != nil {
		t.Fatalf("%s is not a page object: %v", path, err)
	}
	relations, ok := page.Props["relations"].(map[string]any)
	if !ok {
		t.Fatalf("%s has no relations prop: %v", path, page.Props)
	}
	payload, ok := relations[relation].(map[string]any)
	if !ok {
		t.Fatalf("%s has no relation %s: %v", path, relation, relations)
	}

	return payload
}

func rowIDs(payload map[string]any) []float64 {
	var ids []float64
	for _, row := range payload["rows"].([]any) {
		ids = append(ids, row.(map[string]any)["id"].(float64))
	}

	return ids
}

func TestLocationDetailDefersItsRelations(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).
		WithHeader("X-Inertia", "true").
		WithHeader("X-Inertia-Version", panel.AssetVersion()).
		Get("/admin/resources/locations/1").AssertOK().Body
	var page deferredPage
	if err := json.Unmarshal([]byte(body), &page); err != nil {
		t.Fatal(err)
	}

	if relations, _ := page.Props["relations"].(map[string]any); len(relations) != 0 {
		t.Fatalf("relations must load after the first render, got %v", relations)
	}
	var deferred []string
	for _, props := range page.DeferredProps {
		deferred = append(deferred, props...)
	}
	slices.Sort(deferred)
	if !slices.Equal(deferred, []string{"relations.activity", "relations.drivers", "relations.vehicles"}) {
		t.Fatalf("deferred props = %v, want relations.activity, relations.drivers and relations.vehicles", deferred)
	}
}

func TestLocationVehiclesRelationListsItsVehicles(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	vehicles := relationOf(t, client.ActingAs(&admin), "/admin/resources/locations/1", "vehicles")

	if ids := rowIDs(vehicles); !slices.Equal(ids, []float64{2, 1}) {
		t.Fatalf("rows = %v, want vehicles 2 and 1", ids)
	}
	for _, field := range vehicles["fields"].([]any) {
		if field.(map[string]any)["attribute"] == "location_id" {
			t.Fatal("the relation repeats the location column")
		}
	}
	for _, row := range vehicles["rows"].([]any) {
		if _, present := row.(map[string]any)["values"].(map[string]any)["location_id"]; present {
			t.Fatal("a relation row repeats the location")
		}
	}
	if vehicles["create_href"] != "/admin/resources/vehicles/new?via=locations&via_id=1" {
		t.Fatalf("create_href = %v", vehicles["create_href"])
	}
}

func TestRelationSearchAndPaging(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	for index := range 12 {
		vehicle := models.Vehicle{
			LocationID: 1, Year: 2024, Make: "Volvo", Model: "XC90",
			VIN:          fmt.Sprintf("REL%014d", index),
			LicensePlate: fmt.Sprintf("REL-%04d", index),
			FuelType:     "gas", Color: "#1e3a8a", Mileage: 1, Seats: 5, Status: "available",
		}
		if err := model.Create(client.Context(), &vehicle); err != nil {
			t.Fatal(err)
		}
	}
	acting := client.ActingAs(&admin)

	second := relationOf(t, acting, "/admin/resources/locations/1?vehicles_page=2", "vehicles")
	pagination := second["pagination"].(map[string]any)
	if len(rowIDs(second)) != 4 || pagination["last_page"] != float64(2) || pagination["per_page"] != float64(10) {
		t.Fatalf("page 2 = %d rows, pagination %v; want 4 rows of 10 per page over 2 pages", len(rowIDs(second)), pagination)
	}
	if ids := rowIDs(relationOf(t, acting, "/admin/resources/locations/1?vehicles_search=FLT-0002", "vehicles")); !slices.Equal(ids, []float64{2}) {
		t.Fatalf("search FLT-0002 = %v, want vehicle 2", ids)
	}
	for _, page := range []string{"abc", "0", "999"} {
		relationOf(t, acting, "/admin/resources/locations/1?vehicles_page="+page, "vehicles")
	}
	if ids := rowIDs(relationOf(t, acting, "/admin/resources/locations/1?vehicles_search=%25", "vehicles")); len(ids) != 0 {
		t.Fatalf("search %% matched %v; it must match literally", ids)
	}
}

func TestRelationHidesCreateWhenNotAllowed(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	forAdmin := relationOf(t, client.ActingAs(&admin), "/admin/resources/companies/1", "locations")
	forCoordinator := relationOf(t, client.ActingAs(&coordinator), "/admin/resources/companies/1", "locations")

	if forAdmin["create_href"] != "/admin/resources/locations/new?via=companies&via_id=1" {
		t.Fatalf("super admin create_href = %v", forAdmin["create_href"])
	}
	if forCoordinator["create_href"] != nil {
		t.Fatalf("coordinator create_href = %v, want null", forCoordinator["create_href"])
	}
}

func locationDescriptor(t *testing.T, page inertiaPage) map[string]any {
	t.Helper()
	for _, field := range page.Props["fields"].([]any) {
		if descriptor := field.(map[string]any); descriptor["attribute"] == "location_id" {
			return descriptor
		}
	}
	t.Fatal("the form has no location field")

	return nil
}

func TestCreateFromParentLocksTheLocation(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles/new?via=locations&via_id=1")

	if got := page.Props["values"].(map[string]any)["location_id"]; got != float64(1) {
		t.Fatalf("location_id = %v, want 1", got)
	}
	if locationDescriptor(t, page)["locked"] != true {
		t.Fatal("the location must be locked when creating from its page")
	}
}

func TestTamperedViaIsIgnored(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	page := visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/vehicles/new?via=locations&via_id=4")

	if got := page.Props["values"].(map[string]any)["location_id"]; got != nil {
		t.Fatalf("location_id = %v, want no pre-fill", got)
	}
	if _, locked := locationDescriptor(t, page)["locked"]; locked {
		t.Fatal("a location outside scope must not be locked in")
	}
	client.ActingAs(&coordinator).PostJSON("/admin/resources/vehicles", newVehicle("VIA00000000000001", "VIA-0001", globexLocation)).AssertUnprocessable()
}
