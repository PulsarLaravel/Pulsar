package factories

import (
	"context"
	"errors"
	"strings"
	"time"

	permission "github.com/spatie/laravel-permission-go"
	"go.laravel.com/db"
	"go.laravel.com/factory"

	"app/models"
)

var Company = factory.New(func(fake *factory.Faker) models.Company {
	return models.Company{
		Name:           fake.Unique().Company(),
		PrimaryContact: fake.Name(),
		Phone:          fake.PhoneNumber(),
		Website:        fake.URL(),
	}
})

var Location = factory.New(func(fake *factory.Faker) models.Location {
	return models.Location{
		Name:     fake.City() + " Garage",
		Address:  fake.StreetAddress(),
		City:     fake.City(),
		Timezone: "UTC",
		Phone:    fake.PhoneNumber(),
		OpeningHours: db.JSON[models.OpeningHours]{V: models.OpeningHours{
			"monday": {"00:00-24:00"}, "tuesday": {"00:00-24:00"}, "wednesday": {"00:00-24:00"},
			"thursday": {"00:00-24:00"}, "friday": {"00:00-24:00"}, "saturday": {"00:00-24:00"}, "sunday": {"00:00-24:00"},
		}},
	}
}).For("company", Company)

var Vehicle = factory.New(func(fake *factory.Faker) models.Vehicle {
	return models.Vehicle{
		Year:         int64(fake.Number(2022, 2027)),
		Make:         fake.Pick("Mercedes-Benz", "Cadillac", "Tesla", "BMW", "Audi"),
		Model:        fake.Pick("S-Class", "Escalade", "Model S", "7 Series", "A8"),
		VIN:          strings.ToUpper(fake.Unique().Alphanumeric(17)),
		LicensePlate: strings.ToUpper(fake.Unique().Alphanumeric(7)),
		Color:        fake.Pick("#111111", "#f5f5f5", "#1e3a8a"),
		Mileage:      int64(fake.Number(0, 60000)),
		FuelType:     fake.Pick("gas", "diesel", "hybrid", "ev"),
		Seats:        int64(fake.Number(4, 7)),
		Status:       "available",
	}
}).For("location", Location)

var Driver = factory.New(func(fake *factory.Faker) models.Driver {
	return models.Driver{
		Name:          fake.Name(),
		Phone:         fake.PhoneNumber(),
		Email:         fake.Unique().Email(),
		LicenseNumber: strings.ToUpper(fake.Unique().Alphanumeric(10)),
		LicenseExpiry: fake.FutureDate(3 * 365 * 24 * time.Hour),
		Rating:        fake.Decimal(4, 5, 2),
		Status:        "active",
	}
}).For("location", Location)

var Executive = User.For("company", Company)

var Admin = factory.New(func(fake *factory.Faker) models.User {
	return models.User{
		Name:     fake.Name(),
		Email:    fake.Unique().Email(),
		Password: fake.Password(),
		Title:    "Fleet Coordinator",
	}
}).AfterCreating(func(ctx context.Context, user *models.User) error {
	system := permission.WithTeam(ctx, "0")
	registrar := permission.From(system)
	if _, err := registrar.FindRole(system, permission.Name("super-admin"), "web"); errors.Is(err, permission.ErrNotFound) {
		if _, err := registrar.CreateGlobalRole(system, "super-admin", "web"); err != nil {
			return err
		}
	}

	return permission.AssignRole(system, user, permission.Name("super-admin"))
})

var Reservation = factory.New(func(fake *factory.Faker) models.Reservation {
	starts := fake.Future(30 * 24 * time.Hour)
	return models.Reservation{
		StartsAt: starts,
		EndsAt:   starts.Add(48 * time.Hour),
		Status:   "pending",
	}
}).For("user", Executive).For("vehicle", Vehicle)

var Unavailability = factory.New(func(fake *factory.Faker) models.Unavailability {
	starts := fake.Future(30 * 24 * time.Hour)
	return models.Unavailability{
		StartsAt: starts,
		EndsAt:   starts.Add(72 * time.Hour),
		Reason:   fake.Pick("cleaning", "maintenance", "other"),
	}
}).For("unavailable", Vehicle)
