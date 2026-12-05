package feature_test

import (
	"slices"
	"testing"

	"go.laravel.com/laraveltest"
	"go.laravel.com/model"

	"app/models"
	"app/tests"
)

const assignDriver = "/admin/resources/reservations/actions/assign-driver"

func driverOf(t *testing.T, client *laraveltest.Client, id int64) *int64 {
	t.Helper()
	reservation, err := model.Find[models.Reservation](client.Context(), id)
	if err != nil {
		t.Fatal(err)
	}

	return reservation.DriverID
}

func TestAssigningAFreeDriverAtTheLocation(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	toast := toastAfter(t, client.ActingAs(&admin), "/admin/resources/reservations/20", assignDriver, map[string]any{"ids": []int64{20}, "driver_id": "3"})

	if toast != "Assign driver: done." {
		t.Fatalf("toast = %q", toast)
	}
	if driver := driverOf(t, client, 20); driver == nil || *driver != 3 {
		t.Fatalf("driver = %v", driver)
	}
}

func TestADriverFromAnotherLocationIsRefused(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PostJSON(assignDriver, map[string]any{"ids": []int64{20}, "driver_id": "1"}).AssertUnprocessable().Body

	expectInvalid(t, body, "driver_id", "That driver is based at another location.")
	if driver := driverOf(t, client, 20); driver != nil {
		t.Fatalf("driver = %v", *driver)
	}
}

func TestABusyDriverIsRefused(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PostJSON(assignDriver, map[string]any{"ids": []int64{13}, "driver_id": "2"}).AssertUnprocessable().Body

	expectInvalid(t, body, "driver_id", "That driver is not available for those dates.")
	if driver := driverOf(t, client, 13); driver == nil || *driver != 1 {
		t.Fatalf("driver = %v", driver)
	}
}

func TestReassigningTheSameDriverIgnoresItsOwnReservation(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	toast := toastAfter(t, client.ActingAs(&admin), reservationPage, assignDriver, map[string]any{"ids": []int64{13}, "driver_id": "1"})

	if toast != "Assign driver: done." {
		t.Fatalf("toast = %q", toast)
	}
}

func TestDriverActionsOnlyRunOnPendingReservations(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	active := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/reservations/9")
	withoutDriver := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/reservations/20")

	if can := toStrings(active.Props["record"].(map[string]any)["can"].(map[string]any)["actions"]); slices.Contains(can, "assign-driver") || slices.Contains(can, "remove-driver") {
		t.Fatalf("active can = %v", can)
	}
	if can := toStrings(withoutDriver.Props["record"].(map[string]any)["can"].(map[string]any)["actions"]); !slices.Contains(can, "assign-driver") || slices.Contains(can, "remove-driver") {
		t.Fatalf("without driver can = %v", can)
	}
	client.ActingAs(&admin).PostJSON(assignDriver, map[string]any{"ids": []int64{9}, "driver_id": "1"})
	if driver := driverOf(t, client, 9); driver == nil || *driver != 2 {
		t.Fatalf("driver = %v", driver)
	}
}

func TestDriverOptionsFollowTheTeam(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PostJSON("/admin/team", map[string]any{"team": "1"})

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/reservations/20")
	body := client.ActingAs(&admin).PostJSON(assignDriver, map[string]any{"ids": []int64{20}, "driver_id": "4"}).AssertUnprocessable().Body

	var options []any
	for _, action := range page.Props["actions"].([]any) {
		described := action.(map[string]any)
		if described["key"] == "assign-driver" {
			options = described["fields"].([]any)[0].(map[string]any)["options"].([]any)
		}
	}
	values := []string{}
	for _, option := range options {
		described := option.(map[string]any)
		values = append(values, described["value"].(string)+"@"+described["group"].(string))
	}
	if !slices.Equal(values, []string{"3@Acme JFK Garage", "1@Acme O'Hare Garage", "2@Acme O'Hare Garage"}) {
		t.Fatalf("options = %v", values)
	}
	expectInvalid(t, body, "driver_id", "The selected driver is invalid.")
}

func TestRemovingTheDriver(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	toast := toastAfter(t, client.ActingAs(&admin), reservationPage, "/admin/resources/reservations/actions/remove-driver", map[string]any{"ids": []int64{13}})

	if toast != "Remove driver: done." {
		t.Fatalf("toast = %q", toast)
	}
	if driver := driverOf(t, client, 13); driver != nil {
		t.Fatalf("driver = %v", *driver)
	}
}

func TestTheReservationPageShowsExecutiveDriverAndArrival(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	detail := visitPanelPage(t, client.ActingAs(&admin), reservationPage)
	unassigned := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/reservations/20")

	values := detail.Props["record"].(map[string]any)["values"].(map[string]any)
	executive, _ := values["user_id"].(map[string]any)
	driver, _ := values["driver_id"].(map[string]any)
	if executive == nil || executive["id"] != float64(4) || driver == nil || driver["title"] != "Marcus Bell" {
		t.Fatalf("executive %v driver %v", values["user_id"], values["driver_id"])
	}
	if _, present := values["arrival_at"]; !present {
		t.Fatalf("values = %v", values)
	}
	if none := unassigned.Props["record"].(map[string]any)["values"].(map[string]any)["driver_id"]; none != nil {
		t.Fatalf("driver = %v", none)
	}
}
