package seeders

import (
	"os"
	"testing"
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
