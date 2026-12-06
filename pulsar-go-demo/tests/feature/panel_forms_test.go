package feature_test

import (
	"encoding/json"
	"net/http"
	"strconv"
	"testing"

	"go.laravel.com/model"
	"panel.local/panel"

	"app/models"
	"app/tests"
)

const acmeVehicle, acmeLocation, globexLocation, globexVehicle int64 = 1, 1, 4, 6

func newVehicle(vin, plate string, location int64) map[string]any {
	return map[string]any{
		"year": 2024, "make": "Volvo", "model": "XC90", "vin": vin, "license_plate": plate,
		"location_id": location, "color": "#1e3a8a", "mileage": 120, "fuel_type": "hybrid", "seats": 7,
	}
}

func errorsOf(t *testing.T, body string) map[string]any {
	t.Helper()
	var payload struct {
		Errors map[string][]string `json:"errors"`
	}
	if err := json.Unmarshal([]byte(body), &payload); err != nil {
		t.Fatalf("not a JSON error response: %v\n%s", err, body)
	}
	result := map[string]any{}
	for attribute, messages := range payload.Errors {
		result[attribute] = messages[0]
	}

	return result
}

func expectInvalid(t *testing.T, body, attribute, message string) {
	t.Helper()
	if got := errorsOf(t, body)[attribute]; got != message {
		t.Fatalf("errors[%s] = %v, want %q\n%s", attribute, got, message, body)
	}
}

func TestCreateFormRendersTheForm(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).WithHeader("X-Inertia", "true").WithHeader("X-Inertia-Version", panel.AssetVersion()).
		Get("/admin/resources/vehicles/new").AssertOK().Body
	var page inertiaPage
	if err := json.Unmarshal([]byte(body), &page); err != nil {
		t.Fatal(err)
	}
	if page.Component != "Panel/ResourceForm" || page.Props["mode"] != "create" {
		t.Fatalf("page = %s %v, want the create form", page.Component, page.Props["mode"])
	}
}

func TestStoreCreatesACar(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	before, err := model.Query[models.Vehicle]().Count(client.Context())
	if err != nil {
		t.Fatal(err)
	}

	client.ActingAs(&admin).PostJSON("/admin/resources/vehicles", newVehicle("VOLVO000000000001", "NEW-0001", acmeLocation)).AssertRedirect("/admin/resources/vehicles/13")

	after, err := model.Query[models.Vehicle]().Count(client.Context())
	if err != nil {
		t.Fatal(err)
	}
	if after != before+1 {
		t.Fatalf("vehicle count %d -> %d, want one more", before, after)
	}
}

func TestStoreRefusesADuplicateVIN(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	existing, err := model.Find[models.Vehicle](client.Context(), acmeVehicle)
	if err != nil {
		t.Fatal(err)
	}

	body := client.ActingAs(&admin).PostJSON("/admin/resources/vehicles", newVehicle(existing.VIN, "NEW-0002", acmeLocation)).AssertUnprocessable().Body
	expectInvalid(t, body, "vin", "The vin has already been taken.")
}

func TestStoreRefusesALocationFromAnotherCompany(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	body := client.ActingAs(&coordinator).PostJSON("/admin/resources/vehicles", newVehicle("VOLVO000000000002", "NEW-0003", globexLocation)).AssertUnprocessable().Body
	expectInvalid(t, body, "location_id", "The selected location is invalid.")
}

func TestStoreRefusesAFieldThatIsNotOnTheForm(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	attempt := newVehicle("VOLVO000000000003", "NEW-0004", acmeLocation)
	attempt["status"] = "out"

	body := client.ActingAs(&admin).PostJSON("/admin/resources/vehicles", attempt).AssertUnprocessable().Body
	if _, ok := errorsOf(t, body)["status"]; !ok {
		t.Fatalf("status was accepted from the form:\n%s", body)
	}
}

func TestStoreReportsMissingRequiredFields(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PostJSON("/admin/resources/vehicles", map[string]any{"year": 1980}).AssertUnprocessable().Body
	expectInvalid(t, body, "make", "The make field is required.")
	expectInvalid(t, body, "year", "The year field must be at least 1990.")
}

func TestEditKeepsTheVehiclesOwnVIN(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	vehicle, err := model.Find[models.Vehicle](client.Context(), acmeVehicle)
	if err != nil {
		t.Fatal(err)
	}

	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"vin": vehicle.VIN, "license_plate": "FLT-0001", "mileage": 9000}).
		AssertRedirect("/admin/resources/vehicles/1")
}

func TestEditRefusesAWrongType(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"mileage": "lots"}).AssertUnprocessable().Body
	expectInvalid(t, body, "mileage", "The mileage field must be a whole number.")
}

func TestVehicleWithReservationsCannotBeDeleted(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).WithHeader("Accept", "application/json").Delete("/admin/resources/vehicles/1").AssertStatus(http.StatusForbidden).Body
	var payload struct {
		Message string `json:"message"`
	}
	if err := json.Unmarshal([]byte(body), &payload); err != nil {
		t.Fatal(err)
	}
	if payload.Message != "This vehicle has reservations and can't be deleted." {
		t.Fatalf("message = %q", payload.Message)
	}
}

func TestVehicleWithoutReservationsCanBeDeleted(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PostJSON("/admin/resources/vehicles", newVehicle("VOLVO000000000004", "NEW-0005", acmeLocation)).AssertRedirect("/admin/resources/vehicles/13")
	created, err := model.Query[models.Vehicle]().WhereEq("license_plate", "NEW-0005").First(client.Context())
	if err != nil {
		t.Fatal(err)
	}

	client.ActingAs(&admin).Delete("/admin/resources/vehicles/" + itoa(created.ID)).AssertRedirect("/admin/resources/vehicles")
	if _, err := model.Find[models.Vehicle](client.Context(), created.ID); err == nil {
		t.Fatal("the vehicle still exists after delete")
	}
}

func TestCoordinatorCannotOpenAnotherCompaniesEditForm(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	client.ActingAs(&coordinator).Get("/admin/resources/vehicles/" + itoa(globexVehicle) + "/edit").AssertNotFound()
}

func itoa(n int64) string {
	return strconv.FormatInt(n, 10)
}

func TestStoreUsesTheFieldsOwnMessages(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PostJSON("/admin/resources/vehicles", newVehicle("VOLVO000000000005", "FLT-0001", acmeLocation)).AssertUnprocessable().Body
	expectInvalid(t, body, "license_plate", "That plate is already registered to another vehicle.")

	attempt := newVehicle("VOLVO000000000006", "", acmeLocation)
	body = client.ActingAs(&admin).PostJSON("/admin/resources/vehicles", attempt).AssertUnprocessable().Body
	expectInvalid(t, body, "license_plate", "Every vehicle needs a license plate.")
}
