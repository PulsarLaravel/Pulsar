package feature_test

import (
	"errors"
	"reflect"
	"testing"
	"time"

	"go.laravel.com/db"
	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"go.laravel.com/web"

	"app/database/factories"
	"app/fleet"
	"app/models"
	"app/tests"
)

type fleetFixture struct {
	client    *laraveltest.Client
	company   models.Company
	location  models.Location
	vehicle   models.Vehicle
	driver    models.Driver
	executive models.User
}

func newFleet(t *testing.T) fleetFixture {
	t.Helper()
	client := tests.New(t)
	company := client.Create(factories.Company)
	location := client.Create(factories.Location.For("company", company))
	return fleetFixture{
		client:    client,
		company:   company,
		location:  location,
		vehicle:   client.Create(factories.Vehicle.For("location", location)),
		driver:    client.Create(factories.Driver.For("location", location)),
		executive: client.Create(factories.Executive.For("company", company)),
	}
}

func at(value string) time.Time {
	parsed, err := time.Parse(time.RFC3339, value)
	if err != nil {
		panic(err)
	}
	return parsed
}

func (fixture fleetFixture) book(t *testing.T, starts, ends, status string) models.Reservation {
	t.Helper()
	return fixture.client.Create(factories.Reservation.For("user", fixture.executive).For("vehicle", fixture.vehicle), func(reservation *models.Reservation) {
		reservation.StartsAt, reservation.EndsAt, reservation.Status = at(starts), at(ends), status
	})
}

func assertFieldError(t *testing.T, err error, field string) {
	t.Helper()
	var input *web.InputError
	if !errors.As(err, &input) {
		t.Fatalf("err = %v, want a validation error on %q", err, field)
	}
	if len(input.Fields.Messages(field)) == 0 {
		t.Fatalf("validation errors = %v, want one on %q", input.Fields, field)
	}
}

func TestOverlapBlocks(t *testing.T) {
	fixture := newFleet(t)
	fixture.book(t, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending")

	ok, err := fleet.VehicleAvailable(fixture.client.Context(), fixture.vehicle.ID, at("2026-12-09T09:00:00Z"), at("2026-12-11T09:00:00Z"), 0)
	if err != nil {
		t.Fatal(err)
	}
	if ok {
		t.Fatal("vehicle reported available during an overlapping pending reservation")
	}
}

func TestBackToBackIsAvailable(t *testing.T) {
	fixture := newFleet(t)
	fixture.book(t, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "active")

	ok, err := fleet.VehicleAvailable(fixture.client.Context(), fixture.vehicle.ID, at("2026-12-10T09:00:00Z"), at("2026-12-12T09:00:00Z"), 0)
	if err != nil {
		t.Fatal(err)
	}
	if !ok {
		t.Fatal("a booking starting exactly when another ends was rejected; ranges must be half-open")
	}
}

func TestCancelledDoesNotBlock(t *testing.T) {
	for _, status := range []string{"cancelled", "completed"} {
		t.Run(status, func(t *testing.T) {
			fixture := newFleet(t)
			fixture.book(t, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", status)

			ok, err := fleet.VehicleAvailable(fixture.client.Context(), fixture.vehicle.ID, at("2026-12-09T09:00:00Z"), at("2026-12-11T09:00:00Z"), 0)
			if err != nil {
				t.Fatal(err)
			}
			if !ok {
				t.Fatalf("a %s reservation blocked availability", status)
			}
		})
	}
}

func TestUnavailabilityBlocksVehicleAndDriver(t *testing.T) {
	fixture := newFleet(t)
	fixture.client.Create(factories.Unavailability.For("unavailable", fixture.vehicle), func(unavailability *models.Unavailability) {
		unavailability.StartsAt, unavailability.EndsAt, unavailability.Reason = at("2026-12-08T00:00:00Z"), at("2026-12-15T00:00:00Z"), "maintenance"
	})
	fixture.client.Create(factories.Unavailability.For("unavailable", fixture.driver), func(unavailability *models.Unavailability) {
		unavailability.StartsAt, unavailability.EndsAt, unavailability.Reason = at("2026-12-08T00:00:00Z"), at("2026-12-15T00:00:00Z"), "vacation"
	})
	ctx := fixture.client.Context()
	starts, ends := at("2026-12-09T09:00:00Z"), at("2026-12-10T09:00:00Z")

	if ok, err := fleet.VehicleAvailable(ctx, fixture.vehicle.ID, starts, ends, 0); err != nil || ok {
		t.Fatalf("vehicle available = %v, err %v; want false during maintenance", ok, err)
	}
	if ok, err := fleet.DriverAvailable(ctx, fixture.driver.ID, starts, ends, 0); err != nil || ok {
		t.Fatalf("driver available = %v, err %v; want false during vacation", ok, err)
	}
}

func TestCrossCompanyRejected(t *testing.T) {
	fixture := newFleet(t)
	other := fixture.client.Create(factories.Executive)

	err := fleet.ValidateReservation(fixture.client.Context(), fleet.ReservationInput{
		UserID: other.ID, VehicleID: fixture.vehicle.ID, StartsAt: at("2026-12-08T09:00:00Z"), EndsAt: at("2026-12-10T09:00:00Z"),
	})
	assertFieldError(t, err, "vehicle_id")
}

func TestDriverOtherLocationRejected(t *testing.T) {
	fixture := newFleet(t)
	elsewhere := fixture.client.Create(factories.Location.For("company", fixture.company))
	driver := fixture.client.Create(factories.Driver.For("location", elsewhere))

	err := fleet.ValidateReservation(fixture.client.Context(), fleet.ReservationInput{
		UserID: fixture.executive.ID, VehicleID: fixture.vehicle.ID, DriverID: &driver.ID,
		StartsAt: at("2026-12-08T09:00:00Z"), EndsAt: at("2026-12-10T09:00:00Z"),
	})
	assertFieldError(t, err, "driver_id")
}

func TestEndsBeforeStartsRejected(t *testing.T) {
	fixture := newFleet(t)

	err := fleet.ValidateReservation(fixture.client.Context(), fleet.ReservationInput{
		UserID: fixture.executive.ID, VehicleID: fixture.vehicle.ID, StartsAt: at("2026-12-10T09:00:00Z"), EndsAt: at("2026-12-10T09:00:00Z"),
	})
	assertFieldError(t, err, "ends_at")
}

func TestPickupOutsideOpeningHoursRejected(t *testing.T) {
	fixture := newFleet(t)
	fixture.location.Timezone = "America/Chicago"
	fixture.location.OpeningHours = db.JSON[models.OpeningHours]{V: models.OpeningHours{
		"monday": {"08:00-20:00"}, "tuesday": {"08:00-20:00"}, "wednesday": {"08:00-20:00"},
		"thursday": {"08:00-20:00"}, "friday": {"08:00-20:00"}, "saturday": {"08:00-20:00"}, "sunday": {"08:00-20:00"},
	}}
	if err := model.Save(fixture.client.Context(), &fixture.location); err != nil {
		t.Fatal(err)
	}

	err := fleet.ValidateReservation(fixture.client.Context(), fleet.ReservationInput{
		UserID: fixture.executive.ID, VehicleID: fixture.vehicle.ID, StartsAt: at("2026-12-09T04:00:00Z"), EndsAt: at("2026-12-11T15:00:00Z"),
	})
	assertFieldError(t, err, "starts_at")

	err = fleet.ValidateReservation(fixture.client.Context(), fleet.ReservationInput{
		UserID: fixture.executive.ID, VehicleID: fixture.vehicle.ID, StartsAt: at("2026-12-08T16:00:00Z"), EndsAt: at("2026-12-11T15:00:00Z"),
	})
	if err != nil {
		t.Fatalf("pickup at 10:00 local rejected: %v", err)
	}
}

func TestCheckInUpdatesMileage(t *testing.T) {
	fixture := newFleet(t)
	booking := fixture.book(t, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending")
	ctx := fixture.client.Context()

	start := fixture.vehicle.Mileage
	if err := fleet.CheckOut(ctx, booking.ID, start+100, 100, "clean"); err != nil {
		t.Fatal(err)
	}
	if err := fleet.CheckIn(ctx, booking.ID, start+445, 80, "", ""); err != nil {
		t.Fatal(err)
	}

	vehicle, err := model.Find[models.Vehicle](ctx, fixture.vehicle.ID)
	if err != nil {
		t.Fatal(err)
	}
	reservation, err := model.Find[models.Reservation](ctx, booking.ID)
	if err != nil {
		t.Fatal(err)
	}
	if vehicle.Mileage != start+445 {
		t.Fatalf("vehicle mileage = %d, want %d", vehicle.Mileage, start+445)
	}
	if reservation.Status != "completed" {
		t.Fatalf("status = %q, want completed", reservation.Status)
	}
}

func TestIllegalTransition(t *testing.T) {
	fixture := newFleet(t)
	booking := fixture.book(t, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending")

	err := fleet.CheckIn(fixture.client.Context(), booking.ID, 1, 1, "", "")
	assertFieldError(t, err, "status")
}

func TestOverlapOffTheMinuteBlocks(t *testing.T) {
	fixture := newFleet(t)
	fixture.book(t, "2026-12-08T11:00:00Z", "2026-12-08T12:00:00Z", "pending")

	ok, err := fleet.VehicleAvailable(fixture.client.Context(), fixture.vehicle.ID, at("2026-12-08T10:00:30Z"), at("2026-12-08T11:00:30Z"), 0)
	if err != nil {
		t.Fatal(err)
	}
	if ok {
		t.Fatal("a request overlapping an existing booking by 30 seconds was reported available")
	}
}

func TestCheckInBelowCheckOutOdometerRejected(t *testing.T) {
	fixture := newFleet(t)
	booking := fixture.book(t, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending")
	ctx := fixture.client.Context()
	start := fixture.vehicle.Mileage
	if err := fleet.CheckOut(ctx, booking.ID, start+1000, 100, ""); err != nil {
		t.Fatal(err)
	}

	assertFieldError(t, fleet.CheckIn(ctx, booking.ID, start+10, 80, "", ""), "odometer")

	vehicle, err := model.Find[models.Vehicle](ctx, fixture.vehicle.ID)
	if err != nil {
		t.Fatal(err)
	}
	if vehicle.Mileage != start {
		t.Fatalf("vehicle mileage = %d after a rejected check-in, want %d", vehicle.Mileage, start)
	}
}

func TestCheckOutBelowVehicleMileageRejected(t *testing.T) {
	fixture := newFleet(t)
	fixture.vehicle.Mileage = 5000
	if err := model.Save(fixture.client.Context(), &fixture.vehicle); err != nil {
		t.Fatal(err)
	}
	booking := fixture.book(t, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending")

	assertFieldError(t, fleet.CheckOut(fixture.client.Context(), booking.ID, 10, 100, ""), "odometer")
}

func TestFuelOutOfRangeRejected(t *testing.T) {
	fixture := newFleet(t)
	booking := fixture.book(t, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending")

	assertFieldError(t, fleet.CheckOut(fixture.client.Context(), booking.ID, fixture.vehicle.Mileage, 150, ""), "fuel")
}

func TestOtherCompanysVehicleLooksMissing(t *testing.T) {
	fixture := newFleet(t)
	fixture.book(t, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending")
	outsider := fixture.client.Create(factories.Executive)
	ctx := fixture.client.Context()

	foreign := fleet.ValidateReservation(ctx, fleet.ReservationInput{
		UserID: outsider.ID, VehicleID: fixture.vehicle.ID, StartsAt: at("2026-12-09T09:00:00Z"), EndsAt: at("2026-12-11T09:00:00Z"),
	})
	missing := fleet.ValidateReservation(ctx, fleet.ReservationInput{
		UserID: outsider.ID, VehicleID: 999999, StartsAt: at("2026-12-09T09:00:00Z"), EndsAt: at("2026-12-11T09:00:00Z"),
	})

	var foreignInput, missingInput *web.InputError
	if !errors.As(foreign, &foreignInput) || !errors.As(missing, &missingInput) {
		t.Fatalf("errors = %v / %v, want validation errors", foreign, missing)
	}
	got, want := foreignInput.Fields.Messages("vehicle_id"), missingInput.Fields.Messages("vehicle_id")
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("another company's booked vehicle says %q; a missing vehicle says %q. They must match", got, want)
	}
}
