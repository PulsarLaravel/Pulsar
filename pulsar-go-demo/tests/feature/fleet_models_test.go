package feature_test

import (
	"testing"

	"go.laravel.com/model"

	"app/database/factories"
	"app/models"
	"app/tests"
)

func TestVehicleBelongsToLocationAndCompany(t *testing.T) {
	client := tests.New(t)
	company := client.Create(factories.Company)
	location := client.Create(factories.Location.For("company", company))
	vehicle := client.Create(factories.Vehicle.For("location", location))

	loaded, err := model.Query[models.Vehicle]().With("location").Find(client.Context(), vehicle.ID)
	if err != nil {
		t.Fatal(err)
	}
	if loaded.Location == nil {
		t.Fatal("location not loaded")
	}
	if loaded.Location.CompanyID != company.ID {
		t.Fatalf("vehicle's company = %d, want %d", loaded.Location.CompanyID, company.ID)
	}
}

func TestUnavailabilityMorphsToVehicleAndDriver(t *testing.T) {
	client := tests.New(t)
	vehicle := client.Create(factories.Vehicle)
	driver := client.Create(factories.Driver)

	client.Create(factories.Unavailability.For("unavailable", vehicle), func(unavailability *models.Unavailability) {
		unavailability.Reason = "maintenance"
	})
	client.Create(factories.Unavailability.For("unavailable", driver), func(unavailability *models.Unavailability) {
		unavailability.Reason = "vacation"
	})

	rows, err := model.Query[models.Unavailability]().With("unavailable").OrderBy("id").Get(client.Context())
	if err != nil {
		t.Fatal(err)
	}
	if len(rows) != 2 {
		t.Fatalf("got %d unavailabilities, want 2", len(rows))
	}

	gotVehicle, ok := rows[0].Unavailable.(*models.Vehicle)
	if !ok || gotVehicle.ID != vehicle.ID || rows[0].Reason != "maintenance" {
		t.Fatalf("first row = %T %+v reason %q, want vehicle %d maintenance", rows[0].Unavailable, rows[0].Unavailable, rows[0].Reason, vehicle.ID)
	}
	if rows[0].UnavailableType != "vehicle" {
		t.Fatalf("type column = %q, want vehicle", rows[0].UnavailableType)
	}

	gotDriver, ok := rows[1].Unavailable.(*models.Driver)
	if !ok || gotDriver.ID != driver.ID || rows[1].Reason != "vacation" {
		t.Fatalf("second row = %T reason %q, want driver %d vacation", rows[1].Unavailable, rows[1].Reason, driver.ID)
	}
	if rows[1].UnavailableType != "driver" {
		t.Fatalf("type column = %q, want driver", rows[1].UnavailableType)
	}
}

func TestVINAndPlateUnique(t *testing.T) {
	client := tests.New(t)
	first := client.Create(factories.Vehicle)

	dupVIN := models.Vehicle{LocationID: first.LocationID, Year: 2026, Make: "Audi", Model: "A8", VIN: first.VIN, LicensePlate: "UNIQUE-1", FuelType: "gas", Status: "available"}
	if err := model.Create(client.Context(), &dupVIN); err == nil {
		t.Fatal("second vehicle with the same VIN was created; want a unique-constraint error")
	}

	dupPlate := models.Vehicle{LocationID: first.LocationID, Year: 2026, Make: "Audi", Model: "A8", VIN: "UNIQUEVIN00000001", LicensePlate: first.LicensePlate, FuelType: "gas", Status: "available"}
	if err := model.Create(client.Context(), &dupPlate); err == nil {
		t.Fatal("second vehicle with the same plate was created; want a unique-constraint error")
	}
}
