package seeders

import (
	"os"
	"testing"
	"time"
)

func TestFleetSeedMatchesCanonicalDataset(t *testing.T) {
	canonical, err := os.ReadFile("../../../docs/fleet-seed.json")
	if err != nil {
		t.Fatal(err)
	}
	if string(canonical) != fleetSeedJSON {
		t.Fatal("database/seeders/fleet_seed_data.go is out of date; run node scripts/sync-fleet-seed.mjs from the repo root")
	}
}

func TestFleetMediaMatchesCanonicalFiles(t *testing.T) {
	canonical, err := os.ReadDir("../../../docs/fleet-media")
	if err != nil {
		t.Fatal(err)
	}
	for _, entry := range canonical {
		want, err := os.ReadFile("../../../docs/fleet-media/" + entry.Name())
		if err != nil {
			t.Fatal(err)
		}
		got, err := fleetMedia.ReadFile("media/" + entry.Name())
		if err != nil || string(got) != string(want) {
			t.Fatalf("database/seeders/media/%s is out of date; run node scripts/sync-fleet-seed.mjs from the repo root", entry.Name())
		}
	}
}

func TestShowcaseSeedMatchesCanonicalDataset(t *testing.T) {
	canonical, err := os.ReadFile("../../../docs/showcase-seed.json.gz")
	if err != nil {
		t.Fatal(err)
	}
	if string(canonical) != string(showcaseSeedGzip) {
		t.Fatal("database/seeders/showcase-seed.json.gz is out of date; run node scripts/sync-fleet-seed.mjs from the repo root")
	}
}

func TestShiftSeedMovesBookingsToToday(t *testing.T) {
	seed, err := loadShowcaseSeed()
	if err != nil {
		t.Fatal(err)
	}
	original := seed.Reservations[0].StartsAt
	now := seed.SeedNow.Add(10*24*time.Hour + 5*time.Hour)

	shifted := shiftSeed(seed, now)

	if got := shifted.Reservations[0].StartsAt.Sub(original); got != 10*24*time.Hour {
		t.Fatalf("shift = %v, want 10 days", got)
	}
	active := 0
	for _, reservation := range shifted.Reservations {
		if reservation.Status != "active" {
			continue
		}
		active++
		if reservation.StartsAt.After(now) || reservation.EndsAt.Before(now.Add(-24*time.Hour)) {
			t.Fatalf("active reservation %d runs %v to %v, not around %v", reservation.ID, reservation.StartsAt, reservation.EndsAt, now)
		}
	}
	if active == 0 {
		t.Fatal("the showcase has no active reservations")
	}
}
