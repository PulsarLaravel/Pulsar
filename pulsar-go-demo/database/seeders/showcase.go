package seeders

import (
	"bytes"
	"compress/gzip"
	"context"
	_ "embed"
	"encoding/json"
	"time"

	activitylog "github.com/spatie/laravel-activitylog-go"
	laravel "go.laravel.com"
	"go.laravel.com/event"
)

//go:embed showcase-seed.json.gz
var showcaseSeedGzip []byte

func loadShowcaseSeed() (fleetSeed, error) {
	var seed fleetSeed
	reader, err := gzip.NewReader(bytes.NewReader(showcaseSeedGzip))
	if err != nil {
		return seed, err
	}
	defer reader.Close()
	err = json.NewDecoder(reader).Decode(&seed)

	return seed, err
}

func seedShowcase(ctx context.Context) error {
	if err := laravel.CallSeeder(ctx, "fleet"); err != nil {
		return err
	}
	seed, err := loadShowcaseSeed()
	if err != nil {
		return err
	}
	if err := seedDataset(event.Muted(activitylog.WithoutLogging(ctx)), shiftSeed(seed, time.Now()), false); err != nil {
		return err
	}

	return createDemoAdmin(ctx)
}

func shiftSeed(seed fleetSeed, now time.Time) fleetSeed {
	anchor := seed.SeedNow.UTC().Truncate(24 * time.Hour)
	shift := now.UTC().Truncate(24 * time.Hour).Sub(anchor)
	seed.SeedNow = seed.SeedNow.Add(shift)
	for index := range seed.Reservations {
		seed.Reservations[index].StartsAt = seed.Reservations[index].StartsAt.Add(shift)
		seed.Reservations[index].EndsAt = seed.Reservations[index].EndsAt.Add(shift)
	}
	for index := range seed.Unavailabilities {
		seed.Unavailabilities[index].StartsAt = seed.Unavailabilities[index].StartsAt.Add(shift)
		seed.Unavailabilities[index].EndsAt = seed.Unavailabilities[index].EndsAt.Add(shift)
	}

	return seed
}
