package feature_test

import (
	"testing"

	"go.laravel.com/model"

	"app/models"
	"app/tests"
)

func TestFleetSeedShape(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	ctx := client.Context()

	counts := map[string]func() (int, error){
		"companies":        func() (int, error) { return model.Query[models.Company]().Count(ctx) },
		"locations":        func() (int, error) { return model.Query[models.Location]().Count(ctx) },
		"cars":             func() (int, error) { return model.Query[models.Car]().Count(ctx) },
		"drivers":          func() (int, error) { return model.Query[models.Driver]().Count(ctx) },
		"executives":       func() (int, error) { return model.Query[models.User]().WhereEq("is_admin", false).Count(ctx) },
		"admins":           func() (int, error) { return model.Query[models.User]().WhereEq("is_admin", true).Count(ctx) },
		"reservations":     func() (int, error) { return model.Query[models.Reservation]().Count(ctx) },
		"unavailabilities": func() (int, error) { return model.Query[models.Unavailability]().Count(ctx) },
	}
	want := map[string]int{
		"companies": 3, "locations": 8, "cars": 12, "drivers": 6,
		"executives": 9, "admins": 2, "reservations": 20, "unavailabilities": 5,
	}
	for name, count := range counts {
		got, err := count()
		if err != nil {
			t.Fatal(err)
		}
		if got != want[name] {
			t.Errorf("%s = %d, want %d", name, got, want[name])
		}
	}

	car, err := model.Find[models.Car](ctx, 1)
	if err != nil {
		t.Fatal(err)
	}
	if car.VIN != "WDDUG8FB1LA000001" || car.LicensePlate != "FLT-0001" {
		t.Fatalf("car 1 = %s / %s, want WDDUG8FB1LA000001 / FLT-0001", car.VIN, car.LicensePlate)
	}

	admin, err := model.Query[models.User]().WhereEq("email", "admin@fleet.test").First(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if !admin.IsAdmin || admin.CompanyID != nil {
		t.Fatalf("admin@fleet.test is_admin=%v company=%v, want a super-admin with no company", admin.IsAdmin, admin.CompanyID)
	}

	overdue, err := model.Query[models.Reservation]().
		WhereEq("status", "active").
		WhereLt("ends_at", at("2026-12-07T09:00:00Z")).
		Count(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if overdue != 1 {
		t.Fatalf("overdue active reservations = %d, want 1", overdue)
	}
}
