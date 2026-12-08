package feature_test

import (
	"encoding/json"
	"slices"
	"strings"
	"testing"

	"go.laravel.com/broadcasttest"
	"go.laravel.com/laraveltest"
	"go.laravel.com/model"

	"app/models"
	"app/tests"
)

const reservationPage = "/admin/resources/reservations/13"

func toastAfter(t *testing.T, client *laraveltest.Client, from, path string, body map[string]any) string {
	t.Helper()
	client.WithoutRedirects().From(from).PostJSON(path, body).AssertRedirect(from)

	response := withInertia(client).Get(from).AssertOK()
	var payload struct {
		Flash map[string]any `json:"flash"`
		Props map[string]any `json:"props"`
	}
	if err := json.Unmarshal([]byte(response.Body), &payload); err != nil {
		t.Fatal(err)
	}
	toast, _ := payload.Flash["toast"].(string)
	if toast == "" {
		flash, _ := payload.Props["flash"].(map[string]any)
		toast, _ = flash["toast"].(string)
	}

	return toast
}

func statusOf(t *testing.T, client *laraveltest.Client, id int64) string {
	t.Helper()
	reservation, err := model.Find[models.Reservation](client.Context(), id)
	if err != nil {
		t.Fatal(err)
	}

	return reservation.Status
}

func actionKeys(actions any) []string {
	keys := []string{}
	list, _ := actions.([]any)
	for _, action := range list {
		keys = append(keys, action.(map[string]any)["key"].(string))
	}

	return keys
}

func TestDetailListsRunnableActions(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), reservationPage)

	if keys := actionKeys(page.Props["actions"]); !slices.Equal(keys, []string{"check-out", "check-in", "cancel", "assign-driver", "remove-driver"}) {
		t.Fatalf("actions = %v", keys)
	}
	can := page.Props["record"].(map[string]any)["can"].(map[string]any)
	if runnable := can["actions"]; !slices.Equal(toStrings(runnable), []string{"check-out", "cancel", "assign-driver", "remove-driver"}) {
		t.Fatalf("can.actions = %v, want check-out, cancel and the driver actions", runnable)
	}
	checkIn := page.Props["actions"].([]any)[1].(map[string]any)
	var attributes []string
	for _, field := range checkIn["fields"].([]any) {
		attributes = append(attributes, field.(map[string]any)["attribute"].(string))
	}
	if !slices.Equal(attributes, []string{"odometer", "fuel", "notes", "damage", "damage_photos"}) {
		t.Fatalf("check-in fields = %v", attributes)
	}
}

func toStrings(value any) []string {
	strings := []string{}
	list, _ := value.([]any)
	for _, item := range list {
		strings = append(strings, item.(string))
	}

	return strings
}

func TestCheckOutRunsAndToasts(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	toast := toastAfter(t, client.ActingAs(&admin), reservationPage, "/admin/resources/reservations/actions/check-out",
		map[string]any{"ids": []int64{13}, "odometer": 99999, "fuel": 80, "notes": "Clean"})

	if toast != "Check out: done." {
		t.Fatalf("toast = %q", toast)
	}
	if status := statusOf(t, client, 13); status != "active" {
		t.Fatalf("status = %q, want active", status)
	}
}

func TestCheckInBelowCheckOutReadingShowsTheFieldError(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PostJSON("/admin/resources/reservations/actions/check-in",
		map[string]any{"ids": []int64{9}, "odometer": 1, "fuel": 50}).AssertUnprocessable().Body

	if _, ok := errorsOf(t, body)["odometer"]; !ok {
		t.Fatalf("errors = %v, want odometer", errorsOf(t, body))
	}
	if status := statusOf(t, client, 9); status != "active" {
		t.Fatalf("status = %q, want active", status)
	}
}

func TestActionFieldsAreValidated(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	path := "/admin/resources/reservations/actions/check-out"

	wrongType := client.ActingAs(&admin).PostJSON(path, map[string]any{"ids": []int64{13}, "odometer": 99999, "fuel": "abc"}).AssertUnprocessable().Body
	tooHigh := client.ActingAs(&admin).PostJSON(path, map[string]any{"ids": []int64{13}, "odometer": 99999, "fuel": 150}).AssertUnprocessable().Body

	expectInvalid(t, wrongType, "fuel", "The fuel field must be a whole number.")
	expectInvalid(t, tooHigh, "fuel", "The fuel field must not be greater than 100.")
	if status := statusOf(t, client, 13); status != "pending" {
		t.Fatalf("status = %q, want pending", status)
	}
}

func TestBulkCancelReportsFailures(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	toast := toastAfter(t, client.ActingAs(&admin), "/admin/resources/reservations", "/admin/resources/reservations/actions/cancel",
		map[string]any{"ids": []int64{13, 14, 9}})

	if toast != "Cancel: 2 of 3 done. Reservation #9: not allowed." {
		t.Fatalf("toast = %q", toast)
	}
	if statusOf(t, client, 13) != "cancelled" || statusOf(t, client, 14) != "cancelled" || statusOf(t, client, 9) != "active" {
		t.Fatal("cancel didn't apply to 13 and 14 alone")
	}
}

func TestBulkRunTreatsOutOfScopeIdsAsNotFound(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	toast := toastAfter(t, client.ActingAs(&coordinator), "/admin/resources/reservations", "/admin/resources/reservations/actions/cancel",
		map[string]any{"ids": []int64{13, 16}})

	if toast != "Cancel: 1 of 2 done. Reservation #16: not found." {
		t.Fatalf("toast = %q", toast)
	}
	if status := statusOf(t, client, 16); status != "pending" {
		t.Fatalf("Globex reservation 16 is %q, want pending", status)
	}
}

func TestNonBulkActionRefusesSeveralIds(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PostJSON("/admin/resources/reservations/actions/check-out",
		map[string]any{"ids": []int64{13, 14}, "odometer": 99999, "fuel": 80}).AssertUnprocessable().Body

	expectInvalid(t, body, "ids", "Check out runs on one record at a time.")
	if statusOf(t, client, 13) != "pending" || statusOf(t, client, 14) != "pending" {
		t.Fatal("check-out ran")
	}
}

func TestActionNeedsIds(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	path := "/admin/resources/reservations/actions/cancel"
	many := make([]int64, 101)
	for index := range many {
		many[index] = int64(index + 1)
	}

	none := client.ActingAs(&admin).PostJSON(path, map[string]any{}).AssertUnprocessable().Body
	tooMany := client.ActingAs(&admin).PostJSON(path, map[string]any{"ids": many}).AssertUnprocessable().Body

	expectInvalid(t, none, "ids", "Select at least one record.")
	expectInvalid(t, tooMany, "ids", "Select at most 100 records.")
	if statusOf(t, client, 13) != "pending" {
		t.Fatal("cancel ran")
	}
}

func TestUnknownActionIsNotFound(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PostJSON("/admin/resources/reservations/actions/explode", map[string]any{"ids": []int64{13}}).AssertNotFound()
}

func TestTakeOutOfRotationCreatesUnavailabilities(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	path := "/admin/resources/vehicles/actions/take-out-of-rotation"

	backwards := client.ActingAs(&admin).PostJSON(path, map[string]any{"ids": []int64{1}, "from": "2027-01-10", "until": "2027-01-05", "reason": "cleaning"}).AssertUnprocessable().Body
	broadcasttest.New(client)
	toast := toastAfter(t, client.ActingAs(&admin), "/admin/resources/vehicles", path,
		map[string]any{"ids": []int64{1, 3}, "from": "2027-01-05", "until": "2027-01-06", "reason": "maintenance"})

	expectInvalid(t, backwards, "until", "The until date must be on or after the from date.")
	if toast != "Take out of rotation: 2 done." {
		t.Fatalf("toast = %q", toast)
	}
	created, err := model.Query[models.Unavailability]().WhereEq("unavailable_type", "vehicle").WhereIn("unavailable_id", []int64{1, 3}).WhereEq("reason", "maintenance").WhereRaw("date(starts_at) = '2027-01-05'").Count(client.Context())
	if err != nil {
		t.Fatal(err)
	}
	if created != 2 {
		t.Fatalf("created %d unavailabilities, want 2", created)
	}

	list := listNotifications(t, client.ActingAs(&admin))
	if list.Unread != 2 {
		t.Fatalf("unread = %d, want 2", list.Unread)
	}
	if message, _ := list.Notifications[0]["message"].(string); !strings.HasSuffix(message, "is out of rotation") {
		t.Fatalf("first message = %q", message)
	}
}
