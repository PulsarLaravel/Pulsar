package feature_test

import (
	"context"
	"slices"
	"testing"
	"time"

	"go.laravel.com/date"
	"go.laravel.com/model"

	"app/models"
	"app/tests"
)

func reservationAt(t *testing.T, client interface{ Context() context.Context }, status string, starts, ends time.Time, flight string) models.Reservation {
	t.Helper()
	reservation := models.Reservation{UserID: 1, VehicleID: 1, StartsAt: starts, EndsAt: ends, Status: status}
	if flight != "" {
		reservation.FlightNumber = &flight
	}
	if err := model.Create(client.Context(), &reservation); err != nil {
		t.Fatal(err)
	}

	return reservation
}

func TestCoordinatorSeesOnlyTheirCompanysReservations(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	page := visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/reservations")

	if ids := rowIDs(page.Props); !slices.Equal(ids, []float64{20, 18, 14, 13, 9, 7, 2, 1}) {
		t.Fatalf("rows = %v, want Acme's reservations", ids)
	}
}

func TestReservationsCantBeCreatedEditedOrDeleted(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	index := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/reservations")
	detail := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/reservations/13")

	if index.Props["resource"].(map[string]any)["can_create"] != false {
		t.Fatal("reservations offer a create link")
	}
	can := detail.Props["record"].(map[string]any)["can"].(map[string]any)
	if can["update"] != false || can["delete"] != false {
		t.Fatalf("can = %v, want no update or delete", can)
	}
	client.ActingAs(&admin).Get("/admin/resources/reservations/new").AssertForbidden()
}

func TestOverdueLensListsActiveReservationsPastTheirEnd(t *testing.T) {
	client := tests.New(t)
	admin := fleetUser(t, client.Seed("fleet").Context(), "admin@fleet.test")
	now := date.Now(client.Context()).UTC()
	overdue := reservationAt(t, client, "active", now.Add(-48*time.Hour), now.Add(-time.Hour), "")
	reservationAt(t, client, "active", now.Add(-48*time.Hour), now.Add(24*time.Hour), "")
	reservationAt(t, client, "completed", now.Add(-48*time.Hour), now.Add(-2*time.Hour), "")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/reservations/lenses/overdue")

	if ids := rowIDs(page.Props); !slices.Contains(ids, float64(overdue.ID)) || len(ids) != 1+seededOverdue(t, now) {
		t.Fatalf("rows = %v, want the overdue reservation %d among the overdue ones", ids, overdue.ID)
	}
}

func seededOverdue(t *testing.T, now time.Time) int {
	t.Helper()
	ends := []time.Time{time.Date(2026, 12, 9, 15, 0, 0, 0, time.UTC), time.Date(2026, 12, 8, 15, 0, 0, 0, time.UTC), time.Date(2026, 12, 8, 15, 0, 0, 0, time.UTC), time.Date(2026, 12, 6, 15, 0, 0, 0, time.UTC)}
	count := 0
	for _, end := range ends {
		if end.Before(now) {
			count++
		}
	}

	return count
}

func TestAirportPickupsLensListsSoonFlights(t *testing.T) {
	client := tests.New(t)
	admin := fleetUser(t, client.Seed("fleet").Context(), "admin@fleet.test")
	now := date.Now(client.Context()).UTC()
	soon := reservationAt(t, client, "pending", now.Add(3*time.Hour), now.Add(27*time.Hour), "UA 9")
	later := reservationAt(t, client, "pending", now.Add(72*time.Hour), now.Add(96*time.Hour), "UA 10")
	grounded := reservationAt(t, client, "pending", now.Add(2*time.Hour), now.Add(26*time.Hour), "")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/reservations/lenses/airport-pickups")

	ids := rowIDs(page.Props)
	if !slices.Contains(ids, float64(soon.ID)) || slices.Contains(ids, float64(later.ID)) || slices.Contains(ids, float64(grounded.ID)) {
		t.Fatalf("rows = %v, want %d and not %d or %d", ids, soon.ID, later.ID, grounded.ID)
	}
}
