package feature_test

import (
	"encoding/json"
	"net/http"
	"testing"

	"go.laravel.com/model"

	"app/models"
	"app/tests"
)

const acmeDriver, globexDriver int64 = 1, 4

func newDriver(license string, location int64) map[string]any {
	return map[string]any{
		"name": "Ada Lovelace", "location_id": location, "phone": "+1 312 555 0199", "email": "ada@drivers.test",
		"license_number": license, "license_expiry": "2029-01-31",
	}
}

func TestDriverDetailShowsTheLicenseExpiryAsADate(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/drivers/1")

	values := page.Props["record"].(map[string]any)["values"].(map[string]any)
	if values["name"] != "Marcus Bell" || values["license_expiry"] != "2028-04-30" {
		t.Fatalf("values = %v, want Marcus Bell with a license expiring 2028-04-30", values)
	}
}

func TestStoreCreatesADriverWithItsLicenseExpiry(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PostJSON("/admin/resources/drivers", newDriver("IL-D400-9001", acmeLocation)).AssertRedirect("/admin/resources/drivers/7")

	driver, err := model.Find[models.Driver](client.Context(), 7)
	if err != nil {
		t.Fatal(err)
	}
	if driver.LicenseExpiry.String() != "2029-01-31" {
		t.Fatalf("license_expiry = %s, want 2029-01-31", driver.LicenseExpiry)
	}
}

func TestEditChangesTheLicenseExpiry(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/drivers/1", map[string]any{"license_expiry": "2031-12-01"}).AssertRedirect("/admin/resources/drivers/1")

	driver, err := model.Find[models.Driver](client.Context(), acmeDriver)
	if err != nil {
		t.Fatal(err)
	}
	if driver.LicenseExpiry.String() != "2031-12-01" {
		t.Fatalf("license_expiry = %s, want 2031-12-01", driver.LicenseExpiry)
	}
}

func TestStoreRefusesALicenseExpiryThatIsNotADate(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	attempt := newDriver("IL-D400-9002", acmeLocation)
	attempt["license_expiry"] = "next tuesday"

	body := client.ActingAs(&admin).PostJSON("/admin/resources/drivers", attempt).AssertUnprocessable().Body
	expectInvalid(t, body, "license_expiry", "The license expiry field must be a date.")
}

func TestStoreRefusesADuplicateLicenseNumber(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PostJSON("/admin/resources/drivers", newDriver("IL-D400-1001", acmeLocation)).AssertUnprocessable().Body
	expectInvalid(t, body, "license_number", "That license is already on file for another driver.")
}

func TestDriverWithReservationsCannotBeDeleted(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).WithHeader("Accept", "application/json").Delete("/admin/resources/drivers/1").AssertStatus(http.StatusForbidden).Body
	var payload struct {
		Message string `json:"message"`
	}
	if err := json.Unmarshal([]byte(body), &payload); err != nil {
		t.Fatal(err)
	}
	if payload.Message != "This driver has reservations and can't be deleted." {
		t.Fatalf("message = %q", payload.Message)
	}
}

func TestDriverWithoutReservationsCanBeDeleted(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PostJSON("/admin/resources/drivers", newDriver("IL-D400-9003", acmeLocation)).AssertRedirect("/admin/resources/drivers/7")

	client.ActingAs(&admin).Delete("/admin/resources/drivers/7").AssertRedirect("/admin/resources/drivers")
	if _, err := model.Find[models.Driver](client.Context(), 7); err == nil {
		t.Fatal("the driver still exists after delete")
	}
}

func TestCoordinatorCannotSeeAnotherCompanysDriver(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	client.ActingAs(&coordinator).Get("/admin/resources/drivers/" + itoa(globexDriver)).AssertNotFound()
	client.ActingAs(&coordinator).Get("/admin/resources/drivers/" + itoa(acmeDriver)).AssertOK()
}

func TestStoreRefusesADriverAtAnotherCompanysLocation(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	body := client.ActingAs(&coordinator).PostJSON("/admin/resources/drivers", newDriver("IL-D400-9004", globexLocation)).AssertUnprocessable().Body
	expectInvalid(t, body, "location_id", "The selected location is invalid.")
}
