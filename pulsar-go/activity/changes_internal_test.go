package activity

import "testing"

func TestSummaryShowsOldAndNewValuesByLabel(t *testing.T) {
	changes := map[string]any{
		"attributes": map[string]any{"mileage": float64(9100), "status": "out", "notes": nil},
		"old":        map[string]any{"mileage": float64(8250), "status": "available", "notes": "Fine"},
	}
	labels := map[string]string{"mileage": "Mileage", "status": "Status"}

	summary := summarize(changes, labels)

	if summary != "Mileage: 8250 → 9100; notes: Fine → empty; Status: available → out" {
		t.Fatalf("summary = %q", summary)
	}
}

func TestSummaryOfACreateListsNewValues(t *testing.T) {
	changes := map[string]any{"attributes": map[string]any{"name": "Acme", "active": true, "rate": 12.5}}

	summary := summarize(changes, map[string]string{"name": "Name"})

	if summary != "active: true; Name: Acme; rate: 12.5" {
		t.Fatalf("summary = %q", summary)
	}
}

func TestSummaryOfNothingIsEmpty(t *testing.T) {
	if summary := summarize([]any{}, nil); summary != "" {
		t.Fatalf("summary = %q, want empty", summary)
	}
}
