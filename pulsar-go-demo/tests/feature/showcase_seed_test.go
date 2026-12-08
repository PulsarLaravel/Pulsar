package feature_test

import (
	"testing"

	"go.laravel.com/model"

	"app/fleet"
	"app/models"
	"app/tests"
)

func TestShowcaseSeedsABigFleetThatFollowsTheRules(t *testing.T) {
	client := tests.New(t).Seed("showcase")
	ctx := client.Context()

	companies, err := model.Query[models.Company]().Count(ctx)
	if err != nil || companies != 53 {
		t.Fatalf("companies = %d, %v, want 53", companies, err)
	}
	reservations, err := model.Query[models.Reservation]().WhereNe("status", "cancelled").OrderBy("id").Get(ctx)
	if err != nil || len(reservations) < 40000 {
		t.Fatalf("reservations = %d, %v, want tens of thousands", len(reservations), err)
	}
	admins, err := model.Query[models.User]().WhereEq("email", "admin@example.com").Count(ctx)
	if err != nil || admins != 1 {
		t.Fatalf("admin@example.com = %d, %v, want the demo admin", admins, err)
	}

	for index, reservation := range reservations {
		if index%10 != 0 {
			continue
		}
		free, err := fleet.VehicleAvailable(ctx, reservation.VehicleID, reservation.StartsAt, reservation.EndsAt, reservation.ID)
		if err != nil || !free {
			t.Fatalf("vehicle %d is double booked by reservation %d: %v", reservation.VehicleID, reservation.ID, err)
		}
		if reservation.DriverID == nil {
			continue
		}
		free, err = fleet.DriverAvailable(ctx, *reservation.DriverID, reservation.StartsAt, reservation.EndsAt, reservation.ID)
		if err != nil || !free {
			t.Fatalf("driver %d is double booked by reservation %d: %v", *reservation.DriverID, reservation.ID, err)
		}
	}
}

func TestPlainSeedBuildsTheShowcaseWithOneDemoAdmin(t *testing.T) {
	client := tests.New(t).Seed()
	ctx := client.Context()

	companies, err := model.Query[models.Company]().Count(ctx)
	if err != nil || companies != 53 {
		t.Fatalf("companies = %d, %v, want the showcase's 50 and the fixture's 3", companies, err)
	}
	admins, err := model.Query[models.User]().WhereEq("email", "admin@example.com").Count(ctx)
	if err != nil || admins != 1 {
		t.Fatalf("admin@example.com = %d, %v, want one demo admin", admins, err)
	}
}
