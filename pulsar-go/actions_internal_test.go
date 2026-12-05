package panel

import "testing"

func TestSummaryForOneRecord(t *testing.T) {
	if got := actionSummary("Check out", "Reservation", 1, nil); got != "Check out: done." {
		t.Fatalf("summary = %q", got)
	}
}

func TestSummaryForManyRecords(t *testing.T) {
	if got := actionSummary("Cancel", "Reservation", 3, nil); got != "Cancel: 3 done." {
		t.Fatalf("summary = %q", got)
	}
}

func TestSummaryNamesFailures(t *testing.T) {
	failures := []actionFailure{{id: 9, reason: "not allowed"}}

	if got := actionSummary("Cancel", "Reservation", 3, failures); got != "Cancel: 2 of 3 done. Reservation #9: not allowed." {
		t.Fatalf("summary = %q", got)
	}
}

func TestSummaryNamesThreeFailuresThenCounts(t *testing.T) {
	failures := []actionFailure{{1, "not found"}, {2, "not allowed"}, {3, "A completed reservation can't make that change"}, {4, "not found"}, {5, "not found"}}

	want := "Cancel: 1 of 6 done. Reservation #1: not found. Reservation #2: not allowed. Reservation #3: A completed reservation can't make that change. And 2 more."
	if got := actionSummary("Cancel", "Reservation", 6, failures); got != want {
		t.Fatalf("summary = %q, want %q", got, want)
	}
}
