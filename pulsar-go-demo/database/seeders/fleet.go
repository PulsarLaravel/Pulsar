package seeders

import (
	"bytes"
	"context"
	"embed"
	"encoding/json"
	"strconv"
	"time"

	activitylog "github.com/spatie/laravel-activitylog-go"
	medialibrary "github.com/spatie/laravel-medialibrary-go"
	spatietags "github.com/spatie/laravel-tags-go"

	"go.laravel.com/db"
	"go.laravel.com/hash"
	"go.laravel.com/model"

	"app/fleet"
	"app/models"
)

//go:embed media
var fleetMedia embed.FS

type fleetSeed struct {
	SeedNow          time.Time               `json:"seed_now"`
	OpeningHours     models.OpeningHours     `json:"opening_hours"`
	Companies        []models.Company        `json:"companies"`
	Locations        []models.Location       `json:"locations"`
	Vehicles         []models.Vehicle        `json:"vehicles"`
	Drivers          []models.Driver         `json:"drivers"`
	Users            []models.User           `json:"users"`
	Unavailabilities []models.Unavailability `json:"unavailabilities"`
	Reservations     []models.Reservation    `json:"reservations"`
	Tags             []seedTags              `json:"tags"`
	Media            []seedMedia             `json:"media"`
}

type seedMedia struct {
	ModelType  string `json:"model_type"`
	ModelID    int64  `json:"model_id"`
	Collection string `json:"collection"`
	File       string `json:"file"`
}

type seedTags struct {
	TaggableType string   `json:"taggable_type"`
	TaggableID   int64    `json:"taggable_id"`
	Type         string   `json:"type"`
	Names        []string `json:"names"`
}

func loadFleetSeed() (fleetSeed, error) {
	var seed fleetSeed
	err := json.Unmarshal([]byte(fleetSeedJSON), &seed)
	return seed, err
}

var fleetTables = []string{"media", "activity_log", "taggables", "tags", "reservations", "unavailabilities", "users", "drivers", "vehicles", "locations", "companies"}

func seedFleet(ctx context.Context) error {
	ctx = activitylog.WithoutLogging(ctx)
	seed, err := loadFleetSeed()
	if err != nil {
		return err
	}
	if err := clearFleet(ctx); err != nil {
		return err
	}
	if err := seedDataset(ctx, seed, true); err != nil {
		return err
	}

	return seedRoles(ctx)
}

func seedDataset(ctx context.Context, seed fleetSeed, validate bool) error {
	password, err := hash.Make(ctx, "password")
	if err != nil {
		return err
	}

	for index := range seed.Locations {
		seed.Locations[index].OpeningHours = db.JSON[models.OpeningHours]{V: seed.OpeningHours}
	}
	for index := range seed.Users {
		seed.Users[index].Password = password
		seed.Users[index].EmailVerifiedAt = &seed.SeedNow
	}

	if err := writeAll(ctx, seed.Companies, validate); err != nil {
		return err
	}
	if err := writeAll(ctx, seed.Locations, validate); err != nil {
		return err
	}
	if err := writeAll(ctx, seed.Vehicles, validate); err != nil {
		return err
	}
	if err := writeAll(ctx, seed.Drivers, validate); err != nil {
		return err
	}
	if err := writeAll(ctx, seed.Users, validate); err != nil {
		return err
	}
	if err := writeAll(ctx, seed.Unavailabilities, validate); err != nil {
		return err
	}

	if validate {
		for _, reservation := range seed.Reservations {
			if err := seedReservation(ctx, reservation, validate); err != nil {
				return err
			}
		}
	} else {
		for index := range seed.Reservations {
			checkedOut(&seed.Reservations[index])
		}
		if err := model.InsertMany(ctx, seed.Reservations); err != nil {
			return err
		}
	}
	for _, assigned := range seed.Tags {
		owner := spatietags.Owner{Type: assigned.TaggableType, ID: assigned.TaggableID}
		selection := spatietags.Selection{Type: &assigned.Type}
		if err := spatietags.From(ctx).SyncWithType(ctx, owner, spatietags.Names(assigned.Names...), selection); err != nil {
			return err
		}
	}
	for _, attached := range seed.Media {
		if err := seedMediaFile(ctx, attached); err != nil {
			return err
		}
	}

	return nil
}

func seedMediaFile(ctx context.Context, attached seedMedia) error {
	content, err := fleetMedia.ReadFile("media/" + attached.File)
	if err != nil {
		return err
	}
	owner := medialibrary.Owner{Type: attached.ModelType, ID: strconv.FormatInt(attached.ModelID, 10)}
	_, err = medialibrary.From(ctx).AddMediaFromStream(owner, attached.File, bytes.NewReader(content)).ToMediaCollection(ctx, attached.Collection)

	return err
}

func clearFleet(ctx context.Context) error {
	for _, table := range fleetTables {
		if _, err := db.Table(table).Delete(ctx); err != nil {
			return err
		}
	}

	return nil
}

func seedReservation(ctx context.Context, reservation models.Reservation, validate bool) error {
	if validate {
		err := fleet.ValidateReservation(ctx, fleet.ReservationInput{
			UserID:    reservation.UserID,
			VehicleID: reservation.VehicleID,
			DriverID:  reservation.DriverID,
			StartsAt:  reservation.StartsAt,
			EndsAt:    reservation.EndsAt,
		})
		if err != nil {
			return err
		}
	}

	checkedOut(&reservation)

	return model.Create(ctx, &reservation)
}

// checkedOut fills in the check-out and check-in a reservation's status
// implies: active and completed bookings left on a full tank, and
// completed ones came back at 85%.
func checkedOut(reservation *models.Reservation) {
	fullTank, returnedFuel := int64(100), int64(85)
	if reservation.Status == "active" || reservation.Status == "completed" {
		reservation.CheckOutAt = &reservation.StartsAt
		reservation.CheckOutFuel = &fullTank
	}
	if reservation.Status == "completed" {
		reservation.CheckInAt = &reservation.EndsAt
		reservation.CheckInFuel = &returnedFuel
	}
}

// writeAll creates the fixture's rows one model at a time, and inserts a
// big dataset's in multi-row statements.
func writeAll[M any](ctx context.Context, rows []M, oneByOne bool) error {
	if oneByOne {
		return createAll(ctx, rows)
	}

	return model.InsertMany(ctx, rows)
}

func createAll[M any](ctx context.Context, rows []M) error {
	for index := range rows {
		if err := model.Create(ctx, &rows[index]); err != nil {
			return err
		}
	}
	return nil
}
