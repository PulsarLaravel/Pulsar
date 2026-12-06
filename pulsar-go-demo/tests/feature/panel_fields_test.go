package feature_test

import (
	"testing"

	"go.laravel.com/model"

	"app/models"
	"app/tests"
)

func TestVehicleDetailShowsTitleBadgeAndColor(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles/1")

	record := page.Props["record"].(map[string]any)
	if record["title"] != "2026 Mercedes-Benz S-Class · FLT-0001" {
		t.Fatalf("title = %v", record["title"])
	}
	values := record["values"].(map[string]any)
	if values["status"] != "available" || values["color"] != "#111111" {
		t.Fatalf("values = %v, want status available and color #111111", values)
	}
}

func TestDriverRatingIsADecimalString(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/drivers/1")

	values := page.Props["record"].(map[string]any)["values"].(map[string]any)
	if values["rating"] != "4.92" {
		t.Fatalf("rating = %#v, want \"4.92\"", values["rating"])
	}
}

func TestDriverRatingIsValidated(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	cases := map[string]string{
		"4.925": "The rating field may have at most 2 decimal places.",
		"4,9":   "The rating field must be a decimal number.",
		"5.01":  "The rating field must not be greater than 5.",
	}
	for input, message := range cases {
		body := client.ActingAs(&admin).PutJSON("/admin/resources/drivers/1", map[string]any{"rating": input}).AssertUnprocessable().Body
		expectInvalid(t, body, "rating", message)
	}
}

func TestVehicleColorIsStoredLowercase(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"color": "#1E3A8A"}).AssertRedirect("/admin/resources/vehicles/1")

	vehicle, err := model.Find[models.Vehicle](client.Context(), 1)
	if err != nil {
		t.Fatal(err)
	}
	if vehicle.Color != "#1e3a8a" {
		t.Fatalf("color = %q, want #1e3a8a", vehicle.Color)
	}
}

func TestVehicleColorMustBeHex(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	for _, input := range []string{"#FFF", "blue"} {
		body := client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"color": input}).AssertUnprocessable().Body
		expectInvalid(t, body, "color", "The color field must be a hex color like #1e3a8a.")
	}
}
