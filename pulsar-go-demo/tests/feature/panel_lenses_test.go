package feature_test

import (
	"reflect"
	"slices"
	"testing"

	"go.laravel.com/date"
	"go.laravel.com/model"
	"go.laravel.com/numeric"

	"app/models"
	"app/tests"
)

func fieldAttributes(page inertiaPage) []string {
	attributes := []string{}
	for _, field := range page.Props["fields"].([]any) {
		attributes = append(attributes, field.(map[string]any)["attribute"].(string))
	}

	return attributes
}

func TestCarsHighMileageLens(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/cars/lenses/high-mileage")

	if page.Component != "Panel/Lens" {
		t.Fatalf("component = %q, want Panel/Lens", page.Component)
	}
	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{10, 2}) {
		t.Fatalf("rows = %v, want cars 10 and 2, highest mileage first", ids)
	}
	if attributes := fieldAttributes(page); !slices.Equal(attributes, []string{"year", "make", "model", "license_plate", "location_id", "mileage"}) {
		t.Fatalf("fields = %v", attributes)
	}
	if lens := page.Props["lens"]; !reflect.DeepEqual(lens, map[string]any{"key": "high-mileage", "label": "High mileage"}) {
		t.Fatalf("lens = %#v", lens)
	}
	validatePageProps(t, "lens", page.Props)
}

func TestDriversLicensesExpiringLens(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	soon := models.Driver{
		LocationID: 1, Name: "Soon Expiring", Email: "soon@drivers.test", LicenseNumber: "IL-SOON-0001",
		LicenseExpiry: date.Today(client.Context()).AddDays(30), Rating: numeric.MustParse("4.50"), Status: "active",
	}
	if err := model.Create(client.Context(), &soon); err != nil {
		t.Fatal(err)
	}

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/drivers/lenses/licenses-expiring")

	ids := rowIDs(page.Props)
	if !slices.Contains(ids, float64(soon.ID)) || slices.Contains(ids, 1) {
		t.Fatalf("rows = %v, want driver %d and not driver 1", ids, soon.ID)
	}
	if attributes := fieldAttributes(page); !slices.Contains(attributes, "license_expiry") {
		t.Fatalf("fields = %v, want the index fields", attributes)
	}
}

func TestLensStaysInScope(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	page := visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/cars/lenses/high-mileage")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{2}) {
		t.Fatalf("rows = %v, want only Acme's car 2", ids)
	}
}

func TestUnknownLensIsNotFound(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).Get("/admin/resources/cars/lenses/nope").AssertNotFound()
}

func TestLensAppliesFiltersAndSearch(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/cars/lenses/high-mileage?search=Cadillac&filter_location_id=1")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{2}) {
		t.Fatalf("rows = %v, want car 2", ids)
	}
	if value := filtersOf(t, page)["location_id"]["value"]; value != float64(1) {
		t.Fatalf("location value = %#v", value)
	}
	if page.Props["search"] != "Cadillac" {
		t.Fatalf("search = %#v", page.Props["search"])
	}
}

func TestIndexListsLenses(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/cars")

	want := []any{map[string]any{"key": "high-mileage", "label": "High mileage", "href": "/admin/resources/cars/lenses/high-mileage"}}
	if lenses := page.Props["lenses"]; !reflect.DeepEqual(lenses, want) {
		t.Fatalf("lenses = %#v", lenses)
	}
}

func TestUnknownRecordPageIsNotFound(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).Get("/admin/resources/cars/1/history").AssertNotFound()
	client.ActingAs(&admin).Get("/admin/resources/cars/1/edit").AssertOK()
}
