package feature_test

import (
	"encoding/json"
	"net/http"
	"slices"
	"testing"

	activitylog "github.com/spatie/laravel-activitylog-go"
	"go.laravel.com/db"
	"go.laravel.com/laraveltest"

	"app/tests"
)

type loggedActivity struct {
	Description      string
	Event            string
	SubjectType      string
	SubjectID        string
	CauserType       string
	CauserID         string
	AttributeChanges map[string]any
	Properties       map[string]any
}

func activityLog(t *testing.T, client *laraveltest.Client) []loggedActivity {
	t.Helper()
	rows, err := db.Table("activity_log").OrderBy("id").Get[activitylog.Activity](client.Context())
	if err != nil {
		t.Fatal(err)
	}
	logged := make([]loggedActivity, 0, len(rows))
	for _, row := range rows {
		logged = append(logged, loggedActivity{
			Description:      row.Description,
			Event:            row.Event,
			SubjectType:      textOf(row.SubjectType),
			SubjectID:        textOf(row.SubjectID),
			CauserType:       textOf(row.CauserType),
			CauserID:         textOf(row.CauserID),
			AttributeChanges: row.AttributeChanges,
			Properties:       row.Properties,
		})
	}

	return logged
}

func textOf(value *string) string {
	if value == nil {
		return ""
	}

	return *value
}

func jsonText(value any) string {
	encoded, _ := json.Marshal(value)

	return string(encoded)
}

func TestSeedingLeavesTheActivityLogEmpty(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	if logged := activityLog(t, client); len(logged) != 0 {
		t.Fatalf("activity after seeding = %d, want none", len(logged))
	}
}

func TestPanelUpdateLogsTheAdminTheSourceAndOnlyChangedFields(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"mileage": 99001}).AssertRedirect("/admin/resources/vehicles/1")

	logged := activityLog(t, client)
	if len(logged) != 1 {
		t.Fatalf("activity = %+v, want one entry", logged)
	}
	entry := logged[0]
	if entry.Event != "updated" || entry.SubjectType != "vehicle" || entry.SubjectID != "1" || entry.CauserType != "user" || entry.CauserID != itoa(admin.ID) {
		t.Fatalf("entry = %+v", entry)
	}
	if entry.Properties["source"] != "ui" {
		t.Fatalf("properties = %v, want source ui", entry.Properties)
	}
	if jsonText(entry.AttributeChanges) != `{"attributes":{"mileage":99001},"old":{"mileage":8250}}` {
		t.Fatalf("changes = %s", jsonText(entry.AttributeChanges))
	}
}

func TestPanelCreateAndDeleteAreLogged(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PostJSON("/admin/resources/vehicles", newVehicle("VOLVO000000000004", "NEW-0005", acmeLocation)).AssertRedirect("/admin/resources/vehicles/13")
	client.ActingAs(&admin).Delete("/admin/resources/vehicles/13").AssertRedirect("/admin/resources/vehicles")

	events := []string{}
	for _, entry := range activityLog(t, client) {
		events = append(events, entry.Event+" "+entry.SubjectType+" "+entry.SubjectID)
	}
	if !slices.Equal(events, []string{"created vehicle 13", "deleted vehicle 13"}) {
		t.Fatalf("events = %v", events)
	}
}

func TestPanelPasswordsAreNeverLogged(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/users/3", map[string]any{"name": "Janet Cooper"}).AssertRedirect("/admin/resources/users/3")

	for _, entry := range activityLog(t, client) {
		for _, part := range []string{"attributes", "old"} {
			values, _ := entry.AttributeChanges[part].(map[string]any)
			if _, logged := values["password"]; logged {
				t.Fatalf("password was logged: %v", entry.AttributeChanges)
			}
		}
	}
}

func TestBulkActionLogsARunForEachRecordThatRan(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	toastAfter(t, client.ActingAs(&admin), "/admin/resources/reservations", "/admin/resources/reservations/actions/cancel",
		map[string]any{"ids": []int64{13, 14, 9}})

	runs := []string{}
	for _, entry := range activityLog(t, client) {
		if entry.Event == "run" {
			runs = append(runs, entry.Description+" "+entry.SubjectID+" "+jsonText(entry.Properties))
		}
	}
	want := []string{
		`Ran Cancel 13 {"action":"cancel","source":"ui"}`,
		`Ran Cancel 14 {"action":"cancel","source":"ui"}`,
	}
	if !slices.Equal(runs, want) {
		t.Fatalf("runs = %v, want %v", runs, want)
	}
}

func TestAFailedWriteLeavesNoActivity(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	grantAcmeRole(t, client, "", "auditor", "view vehicles", "delete roles")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"mileage": "lots"}).AssertUnprocessable()
	actingAsFleetUser(t, client, "coordinator@acme.test").
		PutJSON("/admin/resources/users/3", map[string]any{"name": "Janet Cooper", "roles": []any{"auditor"}}).
		AssertUnprocessable()

	if logged := activityLog(t, client); len(logged) != 0 {
		t.Fatalf("activity = %+v, want none after failed writes", logged)
	}
}

func TestCoordinatorSeesOnlyAcmeActivity(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"mileage": 99001}).AssertRedirect("/admin/resources/vehicles/1")
	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/6", map[string]any{"mileage": 99002}).AssertRedirect("/admin/resources/vehicles/6")

	everything := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/activity")
	acme := visitPanelPage(t, actingAsFleetUser(t, client, "coordinator@acme.test"), "/admin/resources/activity")

	if ids := rowIDsOf(rowsOf(t, everything)); !slices.Equal(ids, []float64{2, 1}) {
		t.Fatalf("admin rows = %v, want 2 and 1", ids)
	}
	rows := rowsOf(t, acme)
	if ids := rowIDsOf(rows); !slices.Equal(ids, []float64{1}) {
		t.Fatalf("coordinator rows = %v, want only the Acme vehicle's activity", ids)
	}
	if changes := rows[0]["values"].(map[string]any)["changes"]; changes != "Mileage: 8250 → 99001" {
		t.Fatalf("changes = %v", changes)
	}
	validatePageProps(t, "resource-index", acme.Props)
}

func TestVehicleDetailShowsItsActivity(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"mileage": 99001}).AssertRedirect("/admin/resources/vehicles/1")
	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/2", map[string]any{"mileage": 99002}).AssertRedirect("/admin/resources/vehicles/2")

	relation := relationOf(t, client.ActingAs(&admin), "/admin/resources/vehicles/1", "activity")

	if ids := rowIDs(relation); !slices.Equal(ids, []float64{1}) {
		t.Fatalf("vehicle 1 activity = %v, want only its own", ids)
	}
}

func TestActivityCanBeFilteredByEvent(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PostJSON("/admin/resources/vehicles", newVehicle("VOLVO000000000004", "NEW-0005", acmeLocation)).AssertRedirect("/admin/resources/vehicles/13")
	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/13", map[string]any{"mileage": 12}).AssertRedirect("/admin/resources/vehicles/13")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/activity?filter_event=created")

	if ids := rowIDsOf(rowsOf(t, page)); !slices.Equal(ids, []float64{1}) {
		t.Fatalf("created rows = %v, want 1", ids)
	}
}

func TestActivityIsReadOnly(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"mileage": 99001}).AssertRedirect("/admin/resources/vehicles/1")
	acting := client.ActingAs(&admin)

	acting.Get("/admin/resources/activity/new").AssertStatus(http.StatusForbidden)
	acting.PutJSON("/admin/resources/activity/1", map[string]any{"description": "x"}).AssertStatus(http.StatusForbidden)
	acting.Delete("/admin/resources/activity/1").AssertStatus(http.StatusForbidden)
}

func TestAViewerWithoutViewActivityIsKeptOut(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	actingAsFleetUser(t, client, "robert@acme.test").Get("/admin/resources/activity").AssertStatus(http.StatusForbidden)
}

func TestAnUpdateThatChangesNoLoggedFieldLeavesNoActivity(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	toastAfter(t, client.ActingAs(&admin), "/admin/resources/reservations", "/admin/resources/reservations/actions/cancel",
		map[string]any{"ids": []int64{13}})

	events := []string{}
	for _, entry := range activityLog(t, client) {
		events = append(events, entry.Event+" "+entry.SubjectType+" "+entry.SubjectID)
	}
	if !slices.Equal(events, []string{"updated reservation 13", "run reservation 13"}) {
		t.Fatalf("events = %v", events)
	}
}

func TestCoordinatorCannotOpenAnotherCompanysActivity(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/6", map[string]any{"mileage": 99002}).AssertRedirect("/admin/resources/vehicles/6")

	actingAsFleetUser(t, client, "coordinator@acme.test").Get("/admin/resources/activity/1").AssertNotFound()
}
