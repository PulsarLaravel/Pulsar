package feature_test

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"reflect"
	"testing"

	"go.laravel.com/model"

	"app/admin"
	"app/database/factories"
	"app/models"
	"app/tests"
	"panel.local/panel"
)

func seededFleet(t *testing.T) (context.Context, models.User, models.User) {
	t.Helper()
	client := tests.New(t).Seed("fleet")
	ctx := client.Context()
	superAdmin, err := model.Query[models.User]().WhereEq("email", "admin@fleet.test").First(ctx)
	if err != nil {
		t.Fatal(err)
	}
	coordinator, err := model.Query[models.User]().WhereEq("email", "coordinator@acme.test").First(ctx)
	if err != nil {
		t.Fatal(err)
	}

	return panel.WithTeam(ctx, "0"), superAdmin, coordinator
}

func TestGenericReadReturnsDeclaredFieldsOnly(t *testing.T) {
	ctx, superAdmin, _ := seededFleet(t)

	values, err := admin.Cars.Read(ctx, &superAdmin, 1)
	if err != nil {
		t.Fatal(err)
	}

	want := map[string]any{
		"year": int64(2026), "make": "Mercedes-Benz", "model": "S-Class",
		"vin": "WDDUG8FB1LA000001", "license_plate": "FLT-0001",
	}
	for attribute, value := range want {
		if values[attribute] != value {
			t.Fatalf("Read[%s] = %#v, want %#v", attribute, values[attribute], value)
		}
	}
	if _, listed := values["unavailabilities"]; listed {
		t.Fatal("Read returned the unavailabilities relation; it reads only the car's own columns")
	}
	if columns := len(admin.Cars.Fields) - 3; len(values) != columns {
		t.Fatalf("Read returned %d attributes, want the %d declared column fields", len(values), columns)
	}
}

func TestGenericUpdateWritesDeclaredFields(t *testing.T) {
	ctx, superAdmin, _ := seededFleet(t)

	if err := admin.Cars.Update(ctx, &superAdmin, 1, map[string]any{"license_plate": "NEW-0001", "mileage": 999}); err != nil {
		t.Fatal(err)
	}

	values, err := admin.Cars.Read(ctx, &superAdmin, 1)
	if err != nil {
		t.Fatal(err)
	}
	if values["license_plate"] != "NEW-0001" || values["mileage"] != int64(999) {
		t.Fatalf("after update: plate %v, mileage %v; want NEW-0001, 999", values["license_plate"], values["mileage"])
	}
}

func TestNavigationListsResourcesForAdmin(t *testing.T) {
	client := tests.New(t)
	superAdmin := client.Create(factories.Admin)

	var page inertiaPage
	body := client.ActingAs(&superAdmin).WithHeader("X-Inertia", "true").WithHeader("X-Inertia-Version", panel.AssetVersion()).Get("/admin").AssertOK().Body
	if err := json.Unmarshal([]byte(body), &page); err != nil {
		t.Fatal(err)
	}

	want := []any{
		map[string]any{"key": "cars", "label": "Cars", "href": "/admin/resources/cars"},
		map[string]any{"key": "companies", "label": "Companies", "href": "/admin/resources/companies"},
		map[string]any{"key": "drivers", "label": "Drivers", "href": "/admin/resources/drivers"},
		map[string]any{"key": "locations", "label": "Locations", "href": "/admin/resources/locations"},
		map[string]any{"key": "reservations", "label": "Reservations", "href": "/admin/resources/reservations"},
		map[string]any{"key": "unavailabilities", "label": "Unavailabilities", "href": "/admin/resources/unavailabilities"},
		map[string]any{"key": "users", "label": "Users", "href": "/admin/resources/users"},
		map[string]any{"key": "activity", "label": "Activity", "href": "/admin/resources/activity"},
		map[string]any{"key": "roles", "label": "Roles", "href": "/admin/resources/roles"},
		map[string]any{"key": "permissions", "label": "Permissions", "href": "/admin/resources/permissions"},
	}
	if !reflect.DeepEqual(page.Props["navigation"], want) {
		t.Fatalf("navigation = %#v, want %#v", page.Props["navigation"], want)
	}
}

func TestUpdateIgnoresUndeclaredAttributes(t *testing.T) {
	ctx, superAdmin, _ := seededFleet(t)

	err := admin.Cars.Update(ctx, &superAdmin, 1, map[string]any{"status": "out"})
	assertFieldError(t, err, "status")

	car, err := model.Find[models.Car](ctx, 1)
	if err != nil {
		t.Fatal(err)
	}
	if car.Status != "available" {
		t.Fatalf("status = %q after a rejected update, want available", car.Status)
	}
}

func TestExplicitUserNoSession(t *testing.T) {
	ctx, superAdmin, coordinator := seededFleet(t)
	const acmeCar, globexCar = 1, 6

	acme := panel.WithTeam(ctx, "1")
	_, err := admin.Cars.Read(acme, &coordinator, globexCar)
	var status interface{ StatusCode() int }
	if !errors.As(err, &status) || (status.StatusCode() != http.StatusForbidden && status.StatusCode() != http.StatusNotFound) {
		t.Fatalf("coordinator reading a Globex car: err = %v, want a 403 or 404", err)
	}

	if _, err := admin.Cars.Read(ctx, &superAdmin, globexCar); err != nil {
		t.Fatalf("super-admin reading a Globex car: %v", err)
	}
	if _, err := admin.Cars.Read(acme, &coordinator, acmeCar); err != nil {
		t.Fatalf("coordinator reading an Acme car: %v", err)
	}
}

func TestDemoResourcesDeclareRealColumns(t *testing.T) {
	for _, resource := range []interface{ Validate() error }{admin.Cars, admin.Companies, admin.Drivers, admin.Locations} {
		if err := resource.Validate(); err != nil {
			t.Fatal(err)
		}
	}
}

func TestUpdateRejectsValuesOfTheWrongType(t *testing.T) {
	ctx, superAdmin, _ := seededFleet(t)

	assertFieldError(t, admin.Cars.Update(ctx, &superAdmin, 1, map[string]any{"mileage": "lots"}), "mileage")
	assertFieldError(t, admin.Cars.Update(ctx, &superAdmin, 1, map[string]any{"license_plate": nil}), "license_plate")

	car, err := model.Find[models.Car](ctx, 1)
	if err != nil {
		t.Fatalf("car 1 no longer loads after rejected updates: %v", err)
	}
	if car.Mileage != 8250 || car.LicensePlate != "FLT-0001" {
		t.Fatalf("car 1 = mileage %d plate %q, want the seeded 8250 / FLT-0001", car.Mileage, car.LicensePlate)
	}
}
