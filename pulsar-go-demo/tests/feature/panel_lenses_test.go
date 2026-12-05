package feature_test

import (
	"context"
	"reflect"
	"slices"
	"testing"

	laravel "go.laravel.com"
	"go.laravel.com/date"
	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"go.laravel.com/numeric"
	"panel.local/panel"

	"app/admin"
	"app/bootstrap"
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

func clientWithCars(t *testing.T, cars panel.Resource[models.Car, models.User]) *laraveltest.Client {
	t.Helper()
	options := bootstrap.Options()
	options.Packages = []laravel.Package{panel.New(bootstrap.ConfigurePanel, func(panelOptions *panel.Options) {
		panelOptions.Resources = []panel.ResourceDefinition{cars, admin.Companies, admin.Drivers, admin.Locations, admin.Unavailabilities}
	})}

	return tests.NewWith(t, options).Seed("fleet")
}

func orAnyMileage(_ context.Context, _ *models.User, query *model.Builder[models.Car]) (*model.Builder[models.Car], error) {
	return query.WhereGe("mileage", 20000).OrWhereGe("mileage", 0), nil
}

func TestALensUsingOrStaysInScope(t *testing.T) {
	cars := admin.Cars
	cars.Lenses = []panel.Lens[models.Car, models.User]{{Key: "leaky", Label: "Leaky", Query: orAnyMileage}}
	client := clientWithCars(t, cars)
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	page := visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/cars/lenses/leaky")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{5, 4, 3, 2, 1}) {
		t.Fatalf("rows = %v, want only Acme cars", ids)
	}
}

func TestAFilterUsingOrStaysInScope(t *testing.T) {
	cars := admin.Cars
	cars.Filters = append(slices.Clone(cars.Filters), panel.BooleanFilter("leaky", "Leaky", orAnyMileage))
	client := clientWithCars(t, cars)
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	page := visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/cars?filter_leaky=1")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{5, 4, 3, 2, 1}) {
		t.Fatalf("rows = %v, want only Acme cars", ids)
	}
}

func TestHighMileageLensOrdersByMileage(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	newest := models.Car{
		LocationID: 1, Year: 2024, Make: "Volvo", Model: "XC90", VIN: "MILES000000000013", LicensePlate: "MILES-13",
		FuelType: "gas", Color: "#1e3a8a", Mileage: 20500, Seats: 5, Status: "available",
	}
	if err := model.Create(client.Context(), &newest); err != nil {
		t.Fatal(err)
	}

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/cars/lenses/high-mileage")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{10, 2, float64(newest.ID)}) {
		t.Fatalf("rows = %v, want highest mileage first", ids)
	}
}
