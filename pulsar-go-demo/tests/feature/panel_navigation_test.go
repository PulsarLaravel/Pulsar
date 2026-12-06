package feature_test

import (
	"reflect"
	"testing"

	"app/tests"
)

func TestNavigationListsDashboardsThenGroupedResources(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin")

	got := []map[string]any{}
	for _, item := range page.Props["navigation"].([]any) {
		described := item.(map[string]any)
		got = append(got, map[string]any{"key": described["key"], "section": described["section"], "group": described["group"], "icon": described["icon"], "href": described["href"]})
	}
	resource := func(key, group, icon string) map[string]any {
		return map[string]any{"key": key, "section": "resources", "group": group, "icon": icon, "href": "/admin/resources/" + key}
	}
	adminItem := func(key, icon string) map[string]any {
		return map[string]any{"key": key, "section": "admin", "group": nil, "icon": icon, "href": "/admin/resources/" + key}
	}
	want := []map[string]any{
		{"key": "dashboard-fleet", "section": "dashboards", "group": nil, "icon": "layout-dashboard", "href": "/admin"},
		resource("vehicles", "Fleet", "car"),
		resource("companies", "Customers", "building-2"),
		resource("drivers", "Fleet", "user-round"),
		resource("locations", "Fleet", "map-pin"),
		resource("reservations", "Fleet", "calendar-check"),
		resource("unavailabilities", "Fleet", "calendar-x"),
		resource("users", "Customers", "users"),
		adminItem("activity", "history"),
		adminItem("roles", "shield"),
		adminItem("permissions", "key-round"),
	}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("navigation =\n%v\nwant\n%v", got, want)
	}
}
