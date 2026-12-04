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
