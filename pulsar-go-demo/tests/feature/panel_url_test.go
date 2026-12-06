package feature_test

import (
	"fmt"
	"net/url"
	"strings"
	"testing"
	"time"

	"go.laravel.com/model"

	"app/models"
	"app/tests"
)

func TestTheWebsiteIsAURLField(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"website": "https://acme.example"}).AssertRedirect("/admin/resources/companies/1")
	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/companies/1")

	if values := page.Props["record"].(map[string]any)["values"].(map[string]any); values["website"] != "https://acme.example" {
		t.Fatalf("website = %v", values["website"])
	}
	for _, field := range page.Props["fields"].([]any) {
		descriptor := field.(map[string]any)
		if descriptor["attribute"] == "website" && (descriptor["component"] != "url" || descriptor["link_text"] != nil) {
			t.Fatalf("descriptor = %v", descriptor)
		}
	}
	for _, bad := range []string{"ftp://acme.example", "acme.example", "javascript:alert(1)", "https://"} {
		body := client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"website": bad}).AssertUnprocessable().Body
		if !strings.Contains(body, "The website field must be a valid URL.") {
			t.Fatalf("%q: %s", bad, body)
		}
	}
}

func TestURLFieldsInToolSchemas(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")

	schema := listedTool(t, client, token, "companies_update")["inputSchema"].(map[string]any)

	website := schema["properties"].(map[string]any)["website"].(map[string]any)
	if website["type"] != "string" || website["format"] != "uri" || website["maxLength"] != float64(200) {
		t.Fatalf("website = %v", website)
	}
}

func TestALocationShowsItsOpeningHours(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	hours := `{"monday":["08:00-20:00"],"tuesday":["08:00-20:00"],"wednesday":["08:00-20:00"],"thursday":["08:00-20:00"],"friday":["08:00-20:00"],"saturday":["09:00-12:00","13:00-17:00"],"sunday":[]}`
	if _, err := model.Query[models.Location]().WhereEq("id", 2).Update(client.Context(), map[string]any{"opening_hours": hours}); err != nil {
		t.Fatal(err)
	}

	always := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/locations/1").Props["record"].(map[string]any)["values"].(map[string]any)
	split := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/locations/2").Props["record"].(map[string]any)["values"].(map[string]any)

	if always["opening_hours"] != "Mon–Sun 06:00-23:00" {
		t.Fatalf("always = %v", always["opening_hours"])
	}
	if split["opening_hours"] != "Mon–Fri 08:00-20:00; Sat 09:00-12:00, 13:00-17:00; Sun closed" {
		t.Fatalf("split = %v", split["opening_hours"])
	}
}

func TestAReservationOffersCalendarLinks(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	ctx := client.Context()
	admin := fleetUser(t, ctx, "admin@fleet.test")
	reservation, err := model.Query[models.Reservation]().Find(ctx, 1)
	if err != nil {
		t.Fatal(err)
	}
	vehicle, err := model.Query[models.Vehicle]().Find(ctx, reservation.VehicleID)
	if err != nil {
		t.Fatal(err)
	}
	location, err := model.Query[models.Location]().Find(ctx, vehicle.LocationID)
	if err != nil {
		t.Fatal(err)
	}
	zone, err := time.LoadLocation(location.Timezone)
	if err != nil {
		t.Fatal(err)
	}

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/reservations/1")

	values := page.Props["record"].(map[string]any)["values"].(map[string]any)
	google, _ := values["google_calendar"].(string)
	outlook, _ := values["outlook"].(string)
	parsed, err := url.Parse(google)
	if err != nil || !strings.HasPrefix(google, "https://calendar.google.com/calendar/render?") {
		t.Fatalf("google = %q", google)
	}
	query := parsed.Query()
	start := reservation.StartsAt.In(zone).Format("20060102T150405")
	end := reservation.EndsAt.In(zone).Format("20060102T150405")
	if query.Get("dates") != start+"/"+end || query.Get("ctz") != location.Timezone {
		t.Fatalf("google dates %q ctz %q, want %s/%s in %s", query.Get("dates"), query.Get("ctz"), start, end, location.Timezone)
	}
	if !strings.HasPrefix(query.Get("text"), "Reservation: ") || !strings.Contains(query.Get("text"), vehicle.LicensePlate) {
		t.Fatalf("text = %q", query.Get("text"))
	}
	if query.Get("location") != location.Name+", "+location.Address+", "+location.City {
		t.Fatalf("location = %q", query.Get("location"))
	}
	if !strings.HasPrefix(outlook, "https://outlook.live.com/calendar/") {
		t.Fatalf("outlook = %q", outlook)
	}
	for _, field := range page.Props["fields"].([]any) {
		descriptor := field.(map[string]any)
		if descriptor["attribute"] == "google_calendar" && descriptor["link_text"] != "Add to Google Calendar" {
			t.Fatalf("descriptor = %v", descriptor)
		}
		if descriptor["attribute"] == "outlook" && descriptor["link_text"] != "Add to Outlook" {
			t.Fatalf("descriptor = %v", descriptor)
		}
	}
}

func TestAMistypedTimezoneKeepsTheDetailPagesWorking(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	ctx := client.Context()
	admin := fleetUser(t, ctx, "admin@fleet.test")
	reservation, err := model.Query[models.Reservation]().Find(ctx, 1)
	if err != nil {
		t.Fatal(err)
	}
	vehicle, err := model.Query[models.Vehicle]().Find(ctx, reservation.VehicleID)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := model.Query[models.Location]().WhereEq("id", vehicle.LocationID).Update(ctx, map[string]any{"timezone": "Mars/Base"}); err != nil {
		t.Fatal(err)
	}

	location := visitPanelPage(t, client.ActingAs(&admin), fmt.Sprintf("/admin/resources/locations/%d", vehicle.LocationID)).Props["record"].(map[string]any)["values"].(map[string]any)
	values := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/reservations/1").Props["record"].(map[string]any)["values"].(map[string]any)

	if location["opening_hours"] != "Mon–Sun 06:00-23:00" {
		t.Fatalf("opening_hours = %v", location["opening_hours"])
	}
	if values["google_calendar"] != nil || values["outlook"] != nil {
		t.Fatalf("links = %v %v", values["google_calendar"], values["outlook"])
	}
}
