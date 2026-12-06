package feature_test

import (
	"encoding/json"
	"net/url"
	"slices"
	"testing"

	"go.laravel.com/db"
	"go.laravel.com/laraveltest"
	"go.laravel.com/webtest"
	"panel.local/panel"

	"app/admin"
	"app/bootstrap"
	"app/tests"
)

func vehiclePage(t *testing.T, client *laraveltest.Client) deferredPage {
	t.Helper()
	body := withInertia(actingAsFleetUser(t, client, "admin@fleet.test")).Get("/admin/resources/vehicles/1").AssertOK().Body
	var page deferredPage
	if err := json.Unmarshal([]byte(body), &page); err != nil {
		t.Fatal(err)
	}

	return page
}

func deferredList(page deferredPage) []string {
	var deferred []string
	for _, props := range page.DeferredProps {
		deferred = append(deferred, props...)
	}
	slices.Sort(deferred)

	return deferred
}

func loadedRelations(page deferredPage) map[string]any {
	relations, _ := page.Props["relations"].(map[string]any)

	return relations
}

func descriptorNamed(t *testing.T, page deferredPage, attribute string) map[string]any {
	t.Helper()
	fields, _ := page.Props["fields"].([]any)
	for _, field := range fields {
		descriptor := field.(map[string]any)
		if descriptor["attribute"] == attribute {
			return descriptor
		}
	}
	t.Fatalf("no field %q", attribute)

	return nil
}

func TestCollapsedRelationIsOptional(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	page := vehiclePage(t, client)

	if slices.Contains(deferredList(page), "relations.activity") {
		t.Fatalf("deferred = %v, want the collapsed activity card left out", deferredList(page))
	}
	if _, loaded := loadedRelations(page)["activity"]; loaded {
		t.Fatal("the collapsed activity card loaded on the first visit")
	}
	if payload := relationOf(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/vehicles/1", "activity"); payload["rows"] == nil {
		t.Fatalf("partial activity = %v, want rows", payload)
	}
}

func TestTabGroupLoadsOnlyTheTabAskedFor(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	page := vehiclePage(t, client)

	if deferred := deferredList(page); len(deferred) != 0 {
		t.Fatalf("deferred = %v, want none", deferred)
	}
	for _, attribute := range []string{"reservations", "unavailabilities"} {
		if _, loaded := loadedRelations(page)[attribute]; loaded {
			t.Fatalf("the %s tab loaded on the first visit", attribute)
		}
		if payload := relationOf(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/vehicles/1", attribute); payload["rows"] == nil {
			t.Fatalf("partial %s = %v, want rows", attribute, payload)
		}
	}
}

func TestRelationDescriptorsCarryCollapsedAndTab(t *testing.T) {
	page := vehiclePage(t, tests.New(t).Seed("fleet"))

	reservations := descriptorNamed(t, page, "reservations")
	unavailabilities := descriptorNamed(t, page, "unavailabilities")
	activity := descriptorNamed(t, page, "activity")

	if reservations["tab"] != "Bookings" || reservations["collapsed"] != false {
		t.Fatalf("reservations = %v", reservations)
	}
	if unavailabilities["tab"] != "Bookings" || unavailabilities["collapsed"] != false {
		t.Fatalf("unavailabilities = %v", unavailabilities)
	}
	if activity["tab"] != nil || activity["collapsed"] != true {
		t.Fatalf("activity = %v", activity)
	}
}

func TestCollapsedTabGroupIsAllOptional(t *testing.T) {
	options := bootstrap.Options()
	options.Packages = bootstrap.Packages(func(options *panel.Options) {
		for index, definition := range options.Resources {
			if definition.ResourceKey() != "vehicles" {
				continue
			}
			vehicles := admin.Vehicles
			vehicles.Fields = slices.Clone(vehicles.Fields)
			for position, field := range vehicles.Fields {
				if field.Attribute() == "reservations" {
					vehicles.Fields[position] = field.Collapsed()
				}
			}
			options.Resources[index] = vehicles
		}
	})
	page := vehiclePage(t, tests.NewWith(t, options).Seed("fleet"))

	if deferred := deferredList(page); len(deferred) != 0 {
		t.Fatalf("deferred = %v, want the collapsed tab group left out", deferred)
	}
}

func TestOptionalRelationsStayLive(t *testing.T) {
	client, _ := liveClient(t)
	page := visitLivePage(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/vehicles/1")

	assertLiveOn(t, page, "relations.unavailabilities", "panel.unavailabilities")
	assertLiveOn(t, page, "relations.activity", "panel.activity")
}

func newLocation(client *laraveltest.Client, query string) *webtest.Response {
	return withInertia(client).
		WithoutRedirects().
		WithHeader("Accept", "text/html, application/xhtml+xml").
		WithHeader("Referer", "/admin/resources/companies/1").
		PostJSON("/admin/resources/locations"+query, map[string]any{
			"company_id": 1, "name": "Midway Garage", "address": "5700 S Cicero Ave", "city": "Chicago",
			"timezone": "America/Chicago", "phone": "+1 312 555 0199",
		})
}

func TestStoreReturnKeepsTheCardPageAndSearch(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	signedIn := actingAsFleetUser(t, client, "admin@fleet.test")
	back := "/admin/resources/companies/1?locations_page=2&locations_search=hare"

	response := newLocation(signedIn, "?return="+url.QueryEscape(back))

	if location := response.Header.Get("Location"); location != back {
		t.Fatalf("redirect = %d %q, want %q", response.Status, location, back)
	}
}

func TestStoreRedirectsToReturn(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	signedIn := actingAsFleetUser(t, client, "admin@fleet.test")

	response := newLocation(signedIn, "?return="+url.QueryEscape("/admin/resources/companies/1"))

	if location := response.Header.Get("Location"); location != "/admin/resources/companies/1" {
		t.Fatalf("redirect = %d %q, want the company page", response.Status, location)
	}
}

func TestStoreIgnoresForeignReturn(t *testing.T) {
	for _, target := range []string{"//evil.test", "https://evil.test", "/elsewhere", "/admin//x"} {
		t.Run(target, func(t *testing.T) {
			client := tests.New(t).Seed("fleet")
			signedIn := actingAsFleetUser(t, client, "admin@fleet.test")

			response := newLocation(signedIn, "?return="+url.QueryEscape(target))

			if location := response.Header.Get("Location"); location == target || location == "" {
				t.Fatalf("redirect = %d %q, want the new location", response.Status, location)
			}
		})
	}
}

func TestStoreValidationFailureKeepsTheErrorsOnTheParentPage(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	signedIn := actingAsFleetUser(t, client, "admin@fleet.test")

	response := withInertia(signedIn).
		WithoutRedirects().
		WithHeader("Referer", "/admin/resources/companies/1").
		PostJSON("/admin/resources/locations?return="+url.QueryEscape("/admin/resources/companies/1"), map[string]any{"company_id": 1})

	if response.Status != 422 || response.Header.Get("Location") != "" {
		t.Fatalf("response = %d %q, want 422 with no redirect", response.Status, response.Header.Get("Location"))
	}
	if errorsOf(t, response.Body)["name"] == nil {
		t.Fatalf("errors = %s, want the name error", response.Body)
	}
}

func TestAPanelCreatedLocationStoresEmptyOpeningHours(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	newLocation(actingAsFleetUser(t, client, "admin@fleet.test"), "")

	rows, err := db.Table("locations").WhereEq("name", "Midway Garage").Get[struct {
		OpeningHours string `db:"opening_hours"`
	}](client.Context())
	if err != nil || len(rows) != 1 {
		t.Fatalf("locations named Midway Garage = %v, %v", rows, err)
	}
	if rows[0].OpeningHours != "{}" {
		t.Fatalf("opening_hours = %q, want {} as the Rust panel stores", rows[0].OpeningHours)
	}
}
