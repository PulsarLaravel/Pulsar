package feature_test

import (
	"encoding/json"
	"strings"
	"testing"

	"go.laravel.com/laraveltest"

	"app/tests"
)

type crumb struct {
	Label string  `json:"label"`
	Href  *string `json:"href"`
}

func linked(label, href string) crumb {
	return crumb{Label: label, Href: &href}
}

func current(label string) crumb {
	return crumb{Label: label}
}

func breadcrumbsAt(t *testing.T, client *laraveltest.Client, path string) ([]crumb, string) {
	t.Helper()
	body := withInertia(client).Get(path).AssertOK().Body
	var page struct {
		Props struct {
			Breadcrumbs []crumb `json:"breadcrumbs"`
		} `json:"props"`
	}
	if err := json.Unmarshal([]byte(body), &page); err != nil {
		t.Fatalf("%s is not a page object: %v", path, err)
	}

	return page.Props.Breadcrumbs, body
}

func assertTrail(t *testing.T, got []crumb, want ...crumb) {
	t.Helper()
	if len(got) != len(want) {
		t.Fatalf("breadcrumbs = %s, want %s", describeTrail(got), describeTrail(want))
	}
	for index := range want {
		if got[index].Label != want[index].Label || (got[index].Href == nil) != (want[index].Href == nil) || (got[index].Href != nil && *got[index].Href != *want[index].Href) {
			t.Fatalf("breadcrumbs = %s, want %s", describeTrail(got), describeTrail(want))
		}
	}
}

func describeTrail(trail []crumb) string {
	parts := []string{}
	for _, item := range trail {
		href := "null"
		if item.Href != nil {
			href = *item.Href
		}
		parts = append(parts, item.Label+" → "+href)
	}

	return "[" + strings.Join(parts, ", ") + "]"
}

const vehicleOneTitle = "2026 Mercedes-Benz S-Class · FLT-0001"

func TestVehicleDetailBreadcrumbs(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	trail, _ := breadcrumbsAt(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/vehicles/1")

	assertTrail(t, trail,
		linked("Companies", "/admin/resources/companies"),
		linked("Acme Holdings", "/admin/resources/companies/1"),
		linked("Acme O'Hare Garage", "/admin/resources/locations/1"),
		current(vehicleOneTitle),
	)
}

func TestEditBreadcrumbsEndWithEdit(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	trail, _ := breadcrumbsAt(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/vehicles/1/edit")

	assertTrail(t, trail,
		linked("Companies", "/admin/resources/companies"),
		linked("Acme Holdings", "/admin/resources/companies/1"),
		linked("Acme O'Hare Garage", "/admin/resources/locations/1"),
		linked(vehicleOneTitle, "/admin/resources/vehicles/1"),
		current("Edit"),
	)
}

func TestCreateViaBreadcrumbs(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	signedIn := actingAsFleetUser(t, client, "admin@fleet.test")

	via, _ := breadcrumbsAt(t, signedIn, "/admin/resources/vehicles/new?via=locations&via_id=1")
	plain, _ := breadcrumbsAt(t, signedIn, "/admin/resources/vehicles/new")

	assertTrail(t, via,
		linked("Companies", "/admin/resources/companies"),
		linked("Acme Holdings", "/admin/resources/companies/1"),
		linked("Acme O'Hare Garage", "/admin/resources/locations/1"),
		current("New vehicle"),
	)
	assertTrail(t, plain,
		linked("Vehicles", "/admin/resources/vehicles"),
		current("New vehicle"),
	)
}

func TestIndexAndLensBreadcrumbs(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	signedIn := actingAsFleetUser(t, client, "admin@fleet.test")

	index, _ := breadcrumbsAt(t, signedIn, "/admin/resources/vehicles")
	lens, _ := breadcrumbsAt(t, signedIn, "/admin/resources/reservations/lenses/overdue")

	assertTrail(t, index, current("Vehicles"))
	assertTrail(t, lens, linked("Reservations", "/admin/resources/reservations"), current("Overdue returns"))
}

func TestTrailStopsAtHiddenAncestor(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	grantAcmeRole(t, client, "leslie@acme.test", "vehicle-viewer", "view reservations", "view vehicles", "view locations")

	trail, body := breadcrumbsAt(t, actingAsFleetUser(t, client, "leslie@acme.test"), "/admin/resources/reservations/1")

	assertTrail(t, trail,
		linked("Locations", "/admin/resources/locations"),
		linked("Acme O'Hare Garage", "/admin/resources/locations/1"),
		linked(vehicleOneTitle, "/admin/resources/vehicles/1"),
		current("Reservation #1"),
	)
	var page struct {
		Props map[string]json.RawMessage `json:"props"`
	}
	if err := json.Unmarshal([]byte(body), &page); err != nil {
		t.Fatal(err)
	}
	for name, value := range page.Props {
		if name != "team" && strings.Contains(string(value), "Acme Holdings") {
			t.Fatalf("prop %s names the company the user cannot view: %s", name, value)
		}
	}
}

func TestTrailStopsAtNullParent(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	trail, _ := breadcrumbsAt(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/users/1")

	assertTrail(t, trail, linked("Users", "/admin/resources/users"), current("Ada Admin"))
}

func TestDetailBreadcrumbsNameTheRecordWithLiveOn(t *testing.T) {
	client, _ := liveClient(t)
	trail, _ := breadcrumbsAt(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/users/1")

	assertTrail(t, trail, linked("Users", "/admin/resources/users"), current("Ada Admin"))
}
