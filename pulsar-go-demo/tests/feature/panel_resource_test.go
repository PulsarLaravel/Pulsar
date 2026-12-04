package feature_test

import (
	"context"
	"errors"
	"net/http"
	"reflect"
	"testing"

	"go.laravel.com/model"

	"app/admin"
	"app/models"
	"app/tests"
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

	return ctx, superAdmin, coordinator
}

func TestGenericReadReturnsDeclaredFieldsOnly(t *testing.T) {
	ctx, superAdmin, _ := seededFleet(t)

	values, err := admin.CarIdentity.Read(ctx, &superAdmin, 1)
	if err != nil {
		t.Fatal(err)
	}

	want := map[string]any{
		"year": int64(2026), "make": "Mercedes-Benz", "model": "S-Class",
		"vin": "WDDUG8FB1LA000001", "license_plate": "FLT-0001",
	}
	if !reflect.DeepEqual(values, want) {
		t.Fatalf("Read = %#v, want %#v", values, want)
	}
}

func TestGenericUpdateWritesDeclaredFields(t *testing.T) {
	ctx, superAdmin, _ := seededFleet(t)

	if err := admin.Car.Update(ctx, &superAdmin, 1, map[string]any{"license_plate": "NEW-0001", "mileage": 999}); err != nil {
		t.Fatal(err)
	}

	values, err := admin.Car.Read(ctx, &superAdmin, 1)
	if err != nil {
		t.Fatal(err)
	}
	if values["license_plate"] != "NEW-0001" || values["mileage"] != int64(999) {
		t.Fatalf("after update: plate %v, mileage %v; want NEW-0001, 999", values["license_plate"], values["mileage"])
	}
}

func TestUpdateIgnoresUndeclaredAttributes(t *testing.T) {
	ctx, superAdmin, _ := seededFleet(t)

	err := admin.Car.Update(ctx, &superAdmin, 1, map[string]any{"status": "out"})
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

	_, err := admin.Car.Read(ctx, &coordinator, globexCar)
	var status interface{ StatusCode() int }
	if !errors.As(err, &status) || (status.StatusCode() != http.StatusForbidden && status.StatusCode() != http.StatusNotFound) {
		t.Fatalf("coordinator reading a Globex car: err = %v, want a 403 or 404", err)
	}

	if _, err := admin.Car.Read(ctx, &superAdmin, globexCar); err != nil {
		t.Fatalf("super-admin reading a Globex car: %v", err)
	}
	if _, err := admin.Car.Read(ctx, &coordinator, acmeCar); err != nil {
		t.Fatalf("coordinator reading an Acme car: %v", err)
	}
}

func TestDemoResourcesDeclareRealColumns(t *testing.T) {
	for _, resource := range []interface{ Validate() error }{admin.Car, admin.CarIdentity} {
		if err := resource.Validate(); err != nil {
			t.Fatal(err)
		}
	}
}

func TestUpdateRejectsValuesOfTheWrongType(t *testing.T) {
	ctx, superAdmin, _ := seededFleet(t)

	assertFieldError(t, admin.Car.Update(ctx, &superAdmin, 1, map[string]any{"mileage": "lots"}), "mileage")
	assertFieldError(t, admin.Car.Update(ctx, &superAdmin, 1, map[string]any{"license_plate": nil}), "license_plate")

	car, err := model.Find[models.Car](ctx, 1)
	if err != nil {
		t.Fatalf("car 1 no longer loads after rejected updates: %v", err)
	}
	if car.Mileage != 8250 || car.LicensePlate != "FLT-0001" {
		t.Fatalf("car 1 = mileage %d plate %q, want the seeded 8250 / FLT-0001", car.Mileage, car.LicensePlate)
	}
}
