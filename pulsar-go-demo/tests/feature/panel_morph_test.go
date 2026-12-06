package feature_test

import (
	"net/http"
	"reflect"
	"testing"

	"app/tests"
)

func TestUnavailabilityShowsWhatItAppliesTo(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/unavailabilities/1")

	record := page.Props["record"].(map[string]any)
	want := map[string]any{"type": "vehicle", "id": float64(4), "title": "2025 BMW 7 Series · FLT-0004", "href": "/admin/resources/vehicles/4"}
	if got := record["values"].(map[string]any)["unavailable"]; !reflect.DeepEqual(got, want) {
		t.Fatalf("unavailable = %#v, want %#v", got, want)
	}
	if record["title"] != "Maintenance 2026-12-06" {
		t.Fatalf("title = %v", record["title"])
	}
}

func TestUnavailabilityOfADriver(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/unavailabilities/3")

	want := map[string]any{"type": "driver", "id": float64(2), "title": "Priya Shah", "href": "/admin/resources/drivers/2"}
	if got := page.Props["record"].(map[string]any)["values"].(map[string]any)["unavailable"]; !reflect.DeepEqual(got, want) {
		t.Fatalf("unavailable = %#v, want %#v", got, want)
	}
}

func TestVehicleShowsItsUnavailabilities(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	relation := relationOf(t, client.ActingAs(&admin), "/admin/resources/vehicles/4", "unavailabilities")

	if ids := rowIDs(relation); !reflect.DeepEqual(ids, []float64{1}) {
		t.Fatalf("rows = %v, want unavailability 1", ids)
	}
	if relation["create_href"] != nil {
		t.Fatalf("create_href = %v, want null", relation["create_href"])
	}
	for _, field := range relation["fields"].([]any) {
		if field.(map[string]any)["attribute"] == "unavailable" {
			t.Fatal("the relation repeats what it applies to")
		}
	}
}

func TestCoordinatorCannotSeeGlobexUnavailabilities(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	client.ActingAs(&coordinator).Get("/admin/resources/unavailabilities/4").AssertStatus(http.StatusNotFound)
	for _, row := range rowsOf(t, visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/unavailabilities")) {
		if row["id"] == float64(4) {
			t.Fatal("the coordinator's list shows Globex's unavailability 4")
		}
	}
}

func TestUnavailabilitiesAreReadOnly(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	acting := client.ActingAs(&admin)

	acting.Get("/admin/resources/unavailabilities/new").AssertStatus(http.StatusForbidden)
	acting.PutJSON("/admin/resources/unavailabilities/1", map[string]any{"notes": "x"}).AssertStatus(http.StatusForbidden)
	acting.Delete("/admin/resources/unavailabilities/1").AssertStatus(http.StatusForbidden)
}
