package feature_test

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"net/url"
	"os/exec"
	"reflect"
	"regexp"
	"slices"
	"strings"
	"testing"

	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"panel.local/panel"

	"app/models"
	"app/tests"
)

var timestampPattern = regexp.MustCompile(`^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$`)

func fleetUser(t *testing.T, ctx context.Context, email string) models.User {
	t.Helper()
	user, err := model.Query[models.User]().WhereEq("email", email).First(ctx)
	if err != nil {
		t.Fatal(err)
	}

	return user
}

func visitPanelPage(t *testing.T, client *laraveltest.Client, path string) inertiaPage {
	t.Helper()
	var page inertiaPage
	body := client.WithHeader("X-Inertia", "true").WithHeader("X-Inertia-Version", panel.AssetVersion()).
		Get(path).AssertOK().Body
	if err := json.Unmarshal([]byte(body), &page); err != nil {
		t.Fatalf("%s is not a page object: %v\n%s", path, err, body)
	}

	return page
}

func rowsOf(t *testing.T, page inertiaPage) []map[string]any {
	t.Helper()
	raw, ok := page.Props["rows"].([]any)
	if !ok {
		t.Fatalf("rows = %#v, want a list", page.Props["rows"])
	}
	rows := make([]map[string]any, 0, len(raw))
	for _, item := range raw {
		rows = append(rows, item.(map[string]any))
	}

	return rows
}

func validatePageProps(t *testing.T, schema string, props map[string]any) {
	t.Helper()
	body, err := json.Marshal(props)
	if err != nil {
		t.Fatal(err)
	}
	cmd := exec.Command("node", "../../../scripts/validate-protocol.cjs", "../../..", schema)
	cmd.Stdin = strings.NewReader(string(body))
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	out, err := cmd.Output()
	if err != nil {
		t.Fatalf("validating %s: %v\n%s", schema, err, stderr.String())
	}
	var result struct {
		OK     bool
		Errors []map[string]any
	}
	if err := json.Unmarshal(out, &result); err != nil {
		t.Fatal(err)
	}
	if !result.OK {
		t.Fatalf("props do not match %s: %v", schema, result.Errors)
	}
}

func TestIndexListsVehiclesNewestFirst(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles")

	rows := rowsOf(t, page)
	if len(rows) == 0 || rows[0]["id"] != float64(12) {
		t.Fatalf("first row = %v, want vehicle 12", rows[0]["id"])
	}
	want := map[string]any{"page": float64(1), "per_page": float64(25), "total": float64(12), "last_page": float64(1)}
	if !reflect.DeepEqual(page.Props["pagination"], want) {
		t.Fatalf("pagination = %#v, want %#v", page.Props["pagination"], want)
	}
	for _, field := range page.Props["fields"].([]any) {
		if field.(map[string]any)["attribute"] == "vin" {
			t.Fatal("the VIN is hidden from the index but was listed")
		}
	}
}

func TestCompanyAdminSeesOnlyTheirCompanysVehicles(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	ctx := client.Context()
	coordinator := fleetUser(t, ctx, "coordinator@acme.test")
	acmeLocations := []int64{1, 2, 3}

	acmeVehicles, err := model.Query[models.Vehicle]().WhereIn("location_id", acmeLocations).Count(ctx)
	if err != nil {
		t.Fatal(err)
	}
	page := visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/vehicles")

	if got := page.Props["pagination"].(map[string]any)["total"]; got != float64(acmeVehicles) {
		t.Fatalf("total = %v, want Acme's %d vehicles", got, acmeVehicles)
	}
	for _, row := range rowsOf(t, page) {
		location := row["values"].(map[string]any)["location_id"].(map[string]any)["id"].(float64)
		if location < 1 || location > 3 {
			t.Fatalf("vehicle %v is at location %v, which is not Acme's", row["id"], location)
		}
	}
}

func TestSearchMatchesPlate(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	rows := rowsOf(t, visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles?search=FLT-0001"))
	if len(rows) != 1 || rows[0]["id"] != float64(1) {
		t.Fatalf("search FLT-0001 gave %d rows, want exactly vehicle 1", len(rows))
	}
}

func TestSearchTreatsWildcardsLiterally(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	for _, term := range []string{"%", "_"} {
		rows := rowsOf(t, visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles?search="+url.QueryEscape(term)))
		if len(rows) != 0 {
			t.Fatalf("search %q matched %d rows; it must match literally", term, len(rows))
		}
	}
}

func TestSearchMatchesWildcardsAndTheEscapeLiterally(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	ctx := client.Context()
	admin := fleetUser(t, ctx, "admin@fleet.test")
	for id, name := range map[int64]string{1: "S-Class 50% off", 2: "Escalade_V", 3: "Model S!", 4: `7 Series \ M`} {
		if _, err := model.Query[models.Vehicle]().WhereEq("id", id).Update(ctx, map[string]any{"model": name}); err != nil {
			t.Fatal(err)
		}
	}

	for term, want := range map[string][]float64{"%": {1}, "_": {2}, "!": {3}, `\`: {4}, "0%": {1}, "e_v": {2}} {
		rows := rowsOf(t, visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles?search="+url.QueryEscape(term)))
		if ids := rowIDsOf(rows); !slices.Equal(ids, want) {
			t.Errorf("search %q = %v, want only %v", term, ids, want)
		}
	}
}

func TestPageParameterIsForgiving(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	for _, query := range []string{"0", "-3", "abc"} {
		page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles?page="+query)
		if len(rowsOf(t, page)) != 12 || page.Props["pagination"].(map[string]any)["page"] != float64(1) {
			t.Fatalf("page=%s did not fall back to page 1 with 12 rows", query)
		}
	}

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles?page=999")
	if len(rowsOf(t, page)) != 0 || page.Props["pagination"].(map[string]any)["page"] != float64(999) {
		t.Fatal("page=999 should be an empty page 999")
	}
}

func TestDetailShowsVehicle(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles/1")

	record := page.Props["record"].(map[string]any)
	values := record["values"].(map[string]any)
	if values["license_plate"] != "FLT-0001" || values["mileage"] != float64(8250) {
		t.Fatalf("values = %v, want plate FLT-0001 and mileage 8250", values)
	}
	if updated, _ := values["updated_at"].(string); !timestampPattern.MatchString(updated) {
		t.Fatalf("updated_at = %q, want a UTC timestamp", updated)
	}
	if record["can"].(map[string]any)["delete"] != false {
		t.Fatal("vehicle 1 has reservations, so it must not be deletable")
	}
}

func TestDetailOfAnotherCompanysVehicleIsNotFound(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")

	client.ActingAs(&coordinator).Get("/admin/resources/vehicles/6").AssertStatus(http.StatusNotFound)
}

func TestUnknownResourceIsNotFound(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).Get("/admin/resources/planes").AssertStatus(http.StatusNotFound)
}

func TestIndexAndDetailMatchSchemas(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	index := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles")
	validatePageProps(t, "resource-index", index.Props)

	detail := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles/1")
	validatePageProps(t, "resource-detail", detail.Props)
}

func TestLongListsSplitIntoPages(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	for index := range 30 {
		vehicle := models.Vehicle{
			LocationID: 1, Year: 2024, Make: "Volvo", Model: "XC90",
			VIN:          fmt.Sprintf("BULK%013d", index),
			LicensePlate: fmt.Sprintf("BULK-%04d", index),
			FuelType:     "gas", Color: "#1e3a8a", Mileage: 1, Seats: 5, Status: "available",
		}
		if err := model.Create(client.Context(), &vehicle); err != nil {
			t.Fatal(err)
		}
	}

	first := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles")
	if got := len(rowsOf(t, first)); got != 25 {
		t.Fatalf("page 1 has %d rows, want 25", got)
	}
	wantFirst := map[string]any{"page": float64(1), "per_page": float64(25), "total": float64(42), "last_page": float64(2)}
	if !reflect.DeepEqual(first.Props["pagination"], wantFirst) {
		t.Fatalf("page 1 pagination = %#v, want %#v", first.Props["pagination"], wantFirst)
	}

	second := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles?page=2")
	if got := len(rowsOf(t, second)); got != 17 {
		t.Fatalf("page 2 has %d rows, want 17", got)
	}
	seen := map[any]bool{}
	for _, row := range append(rowsOf(t, first), rowsOf(t, second)...) {
		if seen[row["id"]] {
			t.Fatalf("vehicle %v appears on two pages", row["id"])
		}
		seen[row["id"]] = true
	}
}
