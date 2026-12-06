package feature_test

import (
	"testing"

	spatie "github.com/spatie/laravel-permission-go"
	"go.laravel.com/db"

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
		"vehicles":         func() (int, error) { return model.Query[models.Vehicle]().Count(ctx) },
		"drivers":          func() (int, error) { return model.Query[models.Driver]().Count(ctx) },
		"users":            func() (int, error) { return model.Query[models.User]().Count(ctx) },
		"role assignments": func() (int, error) { return db.Table("model_has_roles").Count(ctx) },
		"reservations":     func() (int, error) { return model.Query[models.Reservation]().Count(ctx) },
		"unavailabilities": func() (int, error) { return model.Query[models.Unavailability]().Count(ctx) },
	}
	want := map[string]int{
		"companies": 3, "locations": 8, "vehicles": 12, "drivers": 6,
		"users": 11, "role assignments": 3, "reservations": 20, "unavailabilities": 5,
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

	vehicle, err := model.Find[models.Vehicle](ctx, 1)
	if err != nil {
		t.Fatal(err)
	}
	if vehicle.VIN != "WDDUG8FB1LA000001" || vehicle.LicensePlate != "FLT-0001" {
		t.Fatalf("vehicle 1 = %s / %s, want WDDUG8FB1LA000001 / FLT-0001", vehicle.VIN, vehicle.LicensePlate)
	}

	admin, err := model.Query[models.User]().WhereEq("email", "admin@fleet.test").First(ctx)
	if err != nil {
		t.Fatal(err)
	}
	superAdmin, err := spatie.HasRole(spatie.WithTeam(ctx, "0"), &admin, spatie.Name("super-admin"))
	if err != nil {
		t.Fatal(err)
	}
	if !superAdmin || admin.CompanyID != nil {
		t.Fatalf("admin@fleet.test super-admin=%v company=%v, want a super-admin with no company", superAdmin, admin.CompanyID)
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
