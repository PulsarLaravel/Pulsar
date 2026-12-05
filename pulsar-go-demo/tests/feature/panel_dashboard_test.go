package feature_test

import (
	"reflect"
	"slices"
	"testing"
	"time"

	laravel "go.laravel.com"
	"go.laravel.com/date"
	"go.laravel.com/laraveltest"
	"go.laravel.com/web"
	"panel.local/panel"

	"app/bootstrap"
	"app/tests"
)

func metricsOf(t *testing.T, page inertiaPage) map[string]map[string]any {
	t.Helper()
	metrics := map[string]map[string]any{}
	for _, metric := range page.Props["metrics"].([]any) {
		described := metric.(map[string]any)
		metrics[described["key"].(string)] = described
	}

	return metrics
}

func metricKeys(page inertiaPage) []string {
	keys := []string{}
	for _, metric := range page.Props["metrics"].([]any) {
		keys = append(keys, metric.(map[string]any)["key"].(string))
	}

	return keys
}

func clientWithPanel(t *testing.T, change func(*panel.Options)) *laraveltest.Client {
	t.Helper()
	options := bootstrap.Options()
	options.Packages = []laravel.Package{panel.New(bootstrap.ConfigurePanel, change)}

	return tests.NewWith(t, options).Seed("fleet")
}

func TestHomeShowsTheFleetOverview(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin")

	if page.Props["dashboard"].(map[string]any)["key"] != "fleet" {
		t.Fatalf("dashboard = %v, want fleet", page.Props["dashboard"])
	}
	want := []string{"cars-out", "completed", "reservations-per-day", "cars-by-status", "cars-by-fuel", "utilization"}
	if keys := metricKeys(page); !slices.Equal(keys, want) {
		t.Fatalf("metrics = %v, want %v", keys, want)
	}
	validatePageProps(t, "dashboard", page.Props)
}

func TestCarsOutCountsActiveReservationsToday(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	before := metricsOf(t, visitPanelPage(t, client.ActingAs(&admin), "/admin"))["cars-out"]["value"].(float64)
	now := date.Now(client.Context()).UTC()
	reservationAt(t, client, "active", now.Add(-time.Hour), now.Add(time.Hour), "")
	reservationAt(t, client, "pending", now.Add(-time.Hour), now.Add(time.Hour), "")

	after := metricsOf(t, visitPanelPage(t, client.ActingAs(&admin), "/admin"))["cars-out"]

	if after["value"].(float64) != before+1 || after["previous"] != nil || after["range"] != nil {
		t.Fatalf("cars-out = %v, want %v and no comparison", after, before+1)
	}
}

func TestCompletedComparesWithThePreviousPeriod(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	path := "/admin?range_completed=7"
	before := metricsOf(t, visitPanelPage(t, client.ActingAs(&admin), path))["completed"]
	now := date.Now(client.Context()).UTC()
	reservationAt(t, client, "completed", now.Add(-96*time.Hour), now.Add(-48*time.Hour), "")
	reservationAt(t, client, "completed", now.Add(-96*time.Hour), now.Add(-48*time.Hour), "")
	reservationAt(t, client, "completed", now.Add(-12*24*time.Hour), now.Add(-10*24*time.Hour), "")

	after := metricsOf(t, visitPanelPage(t, client.ActingAs(&admin), path))["completed"]

	if after["value"].(float64) != before["value"].(float64)+2 || after["previous"].(float64) != before["previous"].(float64)+1 {
		t.Fatalf("completed = %v, was %v; want two more now and one more before", after, before)
	}
	if after["range"].(float64) != 7 {
		t.Fatalf("range = %v, want 7", after["range"])
	}
}

func TestTrendHasOnePointPerDayEndingToday(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	path := "/admin?range_reservations-per-day=14"
	today := date.Now(client.Context()).UTC().Format("2006-01-02")
	before := metricsOf(t, visitPanelPage(t, client.ActingAs(&admin), path))["reservations-per-day"]
	now := date.Now(client.Context()).UTC()
	reservationAt(t, client, "pending", now, now.Add(time.Hour), "")

	after := metricsOf(t, visitPanelPage(t, client.ActingAs(&admin), path))["reservations-per-day"]

	points := after["points"].([]any)
	last := points[len(points)-1].(map[string]any)
	lastBefore := before["points"].([]any)[13].(map[string]any)
	if len(points) != 14 || last["date"] != today || last["value"].(float64) != lastBefore["value"].(float64)+1 {
		t.Fatalf("points = %v, want 14 ending today (%s) with one more today", points, today)
	}
	if after["total"].(float64) != before["total"].(float64)+1 {
		t.Fatalf("total = %v, want one more than %v", after["total"], before["total"])
	}
}

func TestBogusRangeFallsBackToTheFirst(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	for _, value := range []string{"999", "abc"} {
		completed := metricsOf(t, visitPanelPage(t, client.ActingAs(&admin), "/admin?range_completed="+value))["completed"]
		if completed["range"].(float64) != 7 {
			t.Fatalf("range_completed=%s gave range %v, want 7", value, completed["range"])
		}
	}
}

func TestPartitionCountsOnlyTheCoordinatorsCars(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	slices := metricsOf(t, visitPanelPage(t, client.ActingAs(&coordinator), "/admin"))["cars-by-status"]["slices"].([]any)

	want := []any{
		map[string]any{"value": "available", "label": "Available", "count": float64(3)},
		map[string]any{"value": "maintenance", "label": "Maintenance", "count": float64(1)},
		map[string]any{"value": "out", "label": "Out", "count": float64(1)},
	}
	if !reflectEqual(slices, want) {
		t.Fatalf("slices = %v, want %v", slices, want)
	}
}

func TestUtilizationIsPerLocationInScope(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	bars := metricsOf(t, visitPanelPage(t, client.ActingAs(&coordinator), "/admin"))["utilization"]["bars"].([]any)

	var labels []string
	var cars float64
	for _, bar := range bars {
		labels = append(labels, bar.(map[string]any)["label"].(string))
		cars += bar.(map[string]any)["target"].(float64)
	}
	if !slices.Equal(labels, []string{"Acme JFK Garage", "Acme Loop Garage", "Acme O'Hare Garage"}) || cars != 5 {
		t.Fatalf("bars = %v, want Acme's three locations and five cars", bars)
	}
}

func TestMetricsHideWhenTheResourceIsDenied(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) {
		options.Gate = func(*web.Request) (bool, error) { return true, nil }
	})
	executive := fleetUser(t, client.Context(), "jane@acme.test")

	page := visitPanelPage(t, client.ActingAs(&executive), "/admin")

	if keys := metricKeys(page); len(keys) != 0 {
		t.Fatalf("metrics = %v, want none for a non-admin", keys)
	}
}

func TestNamedDashboardRenders(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/dashboards/fleet")

	links := page.Props["dashboards"].([]any)
	if page.Props["dashboard"].(map[string]any)["key"] != "fleet" || len(links) != 1 || links[0].(map[string]any)["href"] != "/admin/dashboards/fleet" {
		t.Fatalf("dashboard = %v, links = %v", page.Props["dashboard"], links)
	}
}

func TestUnknownDashboardIsNotFound(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).Get("/admin/dashboards/nope").AssertNotFound()
}

func TestPanelWithoutDashboardsRendersNull(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) {
		options.Dashboards = nil
	})
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin")

	if page.Props["dashboard"] != nil || len(page.Props["metrics"].([]any)) != 0 {
		t.Fatalf("dashboard = %v, metrics = %v, want null and none", page.Props["dashboard"], page.Props["metrics"])
	}
}

func reflectEqual(got, want any) bool {
	return reflect.DeepEqual(got, want)
}
