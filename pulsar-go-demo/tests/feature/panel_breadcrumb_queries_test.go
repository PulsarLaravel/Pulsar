package feature_test

import (
	"context"
	"errors"
	"net/http"
	"sync/atomic"
	"testing"

	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"panel.local/panel"

	"app/admin"
	"app/models"
)

type scopeCounts struct {
	vehicles  atomic.Int32
	locations atomic.Int32
	companies atomic.Int32
}

func counted[M any](calls *atomic.Int32, scope func(context.Context, *models.User, *model.Builder[M]) (*model.Builder[M], error)) func(context.Context, *models.User, *model.Builder[M]) (*model.Builder[M], error) {
	return func(ctx context.Context, as *models.User, query *model.Builder[M]) (*model.Builder[M], error) {
		calls.Add(1)
		if scope == nil {
			return query, nil
		}

		return scope(ctx, as, query)
	}
}

func clientCountingScopes(t *testing.T, counts *scopeCounts) *laraveltest.Client {
	t.Helper()
	vehicles := admin.Vehicles
	vehicles.Scope = counted(&counts.vehicles, vehicles.Scope)
	locations := admin.Locations
	locations.Scope = counted(&counts.locations, locations.Scope)
	companies := admin.Companies
	companies.Scope = counted(&counts.companies, companies.Scope)

	return clientWithPanel(t, func(options *panel.Options) {
		replace(options, vehicles)
		replace(options, locations)
		replace(options, companies)
	})
}

func resetScopeCounts(counts *scopeCounts) {
	counts.vehicles.Store(0)
	counts.locations.Store(0)
	counts.companies.Store(0)
}

func assertScopeCounts(t *testing.T, counts *scopeCounts, vehicles, locations, companies int32) {
	t.Helper()
	if counts.vehicles.Load() != vehicles || counts.locations.Load() != locations || counts.companies.Load() != companies {
		t.Fatalf("loads: vehicles=%d locations=%d companies=%d, want %d %d %d", counts.vehicles.Load(), counts.locations.Load(), counts.companies.Load(), vehicles, locations, companies)
	}
}

func TestDetailBreadcrumbsLoadEachAncestorOnce(t *testing.T) {
	counts := &scopeCounts{}
	signedIn := actingAsFleetUser(t, clientCountingScopes(t, counts), "admin@fleet.test")
	resetScopeCounts(counts)

	breadcrumbsAt(t, signedIn, "/admin/resources/vehicles/1")

	assertScopeCounts(t, counts, 1, 2, 1)
}

func TestEditBreadcrumbsLoadEachAncestorOnce(t *testing.T) {
	counts := &scopeCounts{}
	signedIn := actingAsFleetUser(t, clientCountingScopes(t, counts), "admin@fleet.test")
	resetScopeCounts(counts)

	breadcrumbsAt(t, signedIn, "/admin/resources/vehicles/1/edit")

	assertScopeCounts(t, counts, 1, 2, 1)
}

func TestAnAncestorThatFailsToLoadFailsThePage(t *testing.T) {
	companies := admin.Companies
	companies.Scope = func(context.Context, *models.User, *model.Builder[models.Company]) (*model.Builder[models.Company], error) {
		return nil, errors.New("the companies table is unreachable")
	}
	client := clientWithPanel(t, func(options *panel.Options) {
		replace(options, companies)
	})

	withInertia(actingAsFleetUser(t, client, "admin@fleet.test")).Get("/admin/resources/vehicles/1").AssertStatus(http.StatusInternalServerError)
}

func TestAnUntitledAncestorIsNamedByItsKind(t *testing.T) {
	companies := admin.Companies
	companies.Title = func(models.Company) string { return "" }
	client := clientWithPanel(t, func(options *panel.Options) {
		replace(options, companies)
	})

	trail, _ := breadcrumbsAt(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/vehicles/1")

	assertTrail(t, trail,
		linked("Companies", "/admin/resources/companies"),
		linked("Company #1", "/admin/resources/companies/1"),
		linked("Acme O'Hare Garage", "/admin/resources/locations/1"),
		current(vehicleOneTitle),
	)
}
