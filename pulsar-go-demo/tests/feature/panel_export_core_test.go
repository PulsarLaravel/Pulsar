package feature_test

import (
	"context"
	"fmt"
	"io"
	"slices"
	"strings"
	"sync"
	"testing"

	"go.laravel.com/auth"
	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"panel.local/panel"

	"app/admin"
	"app/models"
	"app/policies"
)

type writtenSheet struct {
	format  string
	headers []string
	rows    [][]any
}

type sheetRecorder struct {
	mu      sync.Mutex
	written []writtenSheet
	headers []string
	rows    [][]any
	failure error
}

func (recorder *sheetRecorder) spreadsheets() *panel.Spreadsheets {
	return &panel.Spreadsheets{
		Write: func(_ context.Context, format string, sink io.Writer, headers []string, rows [][]any) error {
			recorder.mu.Lock()
			defer recorder.mu.Unlock()
			recorder.written = append(recorder.written, writtenSheet{format: format, headers: headers, rows: rows})
			_, err := fmt.Fprintf(sink, "%s sheet", format)

			return err
		},
		Read: func(_ context.Context, _ string, _ []byte) ([]string, [][]any, error) {
			recorder.mu.Lock()
			defer recorder.mu.Unlock()

			return recorder.headers, recorder.rows, recorder.failure
		},
	}
}

func (recorder *sheetRecorder) last(t *testing.T) writtenSheet {
	t.Helper()
	recorder.mu.Lock()
	defer recorder.mu.Unlock()
	if len(recorder.written) == 0 {
		t.Fatal("nothing was written")
	}

	return recorder.written[len(recorder.written)-1]
}

func clientWithSheets(t *testing.T, recorder *sheetRecorder) *laraveltest.Client {
	t.Helper()

	return clientWithPanel(t, func(options *panel.Options) {
		options.Spreadsheets = recorder.spreadsheets()
	})
}

func clientWithoutSheets(t *testing.T) *laraveltest.Client {
	t.Helper()

	return clientWithPanel(t, func(options *panel.Options) {
		options.Spreadsheets = nil
	})
}

func sheetColumn(t *testing.T, sheet writtenSheet, row []any, header string) any {
	t.Helper()
	index := slices.Index(sheet.headers, header)
	if index < 0 {
		t.Fatalf("no %q column in %v", header, sheet.headers)
	}

	return row[index]
}

func sheetIDs(t *testing.T, sheet writtenSheet) []int64 {
	t.Helper()
	ids := []int64{}
	for _, row := range sheet.rows {
		ids = append(ids, sheetColumn(t, sheet, row, "id").(int64))
	}

	return ids
}

func indexTotal(t *testing.T, client *laraveltest.Client, user *models.User, path string) int {
	t.Helper()
	page := visitPanelPage(t, client.ActingAs(user), path)

	return int(page.Props["pagination"].(map[string]any)["total"].(float64))
}

func TestExportWritesTheDetailColumnsOfEveryRecord(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithSheets(t, recorder)
	ctx := client.Context()
	admin := fleetUser(t, ctx, "admin@fleet.test")

	response := client.ActingAs(&admin).Get("/admin/resources/vehicles/export/csv").AssertOK()

	if disposition := response.Header.Get("Content-Disposition"); disposition != `attachment; filename="vehicles.csv"` {
		t.Fatalf("Content-Disposition = %q", disposition)
	}
	if response.Body != "csv sheet" {
		t.Fatalf("body = %q", response.Body)
	}
	sheet := recorder.last(t)
	want := []string{"id", "year", "make", "model", "vin", "license_plate", "location_id", "color", "mileage", "fuel_type", "seats", "status", "notes", "updated_at"}
	if !slices.Equal(sheet.headers, want) {
		t.Fatalf("headers = %v, want %v", sheet.headers, want)
	}
	total, err := model.Query[models.Vehicle]().Count(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if len(sheet.rows) != total || total < 10 {
		t.Fatalf("%d rows, want every one of %d vehicles", len(sheet.rows), total)
	}
	ids := sheetIDs(t, sheet)
	if !slices.IsSortedFunc(ids, func(first, second int64) int { return int(second - first) }) {
		t.Fatalf("ids = %v, want newest first", ids)
	}
	vehicle, err := model.Query[models.Vehicle]().Find(ctx, 1)
	if err != nil {
		t.Fatal(err)
	}
	row := sheet.rows[slices.Index(ids, 1)]
	checks := map[string]any{
		"year":        vehicle.Year,
		"make":        vehicle.Make,
		"vin":         vehicle.VIN,
		"location_id": vehicle.LocationID,
		"mileage":     vehicle.Mileage,
		"fuel_type":   vehicle.FuelType,
		"status":      vehicle.Status,
		"updated_at":  vehicle.UpdatedAt.UTC().Format("2006-01-02T15:04:05Z"),
	}
	for header, value := range checks {
		if got := sheetColumn(t, sheet, row, header); got != value {
			t.Fatalf("%s = %#v, want %#v", header, got, value)
		}
	}
}

func TestExportKeepsToTheSearchAndFilters(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	query := "?search=o&filter_fuel_type=ev"

	client.ActingAs(&admin).Get("/admin/resources/vehicles/export/xlsx" + query).AssertOK()

	sheet := recorder.last(t)
	if sheet.format != "xlsx" {
		t.Fatalf("format = %q", sheet.format)
	}
	want := indexTotal(t, client, &admin, "/admin/resources/vehicles"+query)
	if len(sheet.rows) != want || want == 0 {
		t.Fatalf("%d rows, want the index's %d", len(sheet.rows), want)
	}
	for _, row := range sheet.rows {
		if fuel := sheetColumn(t, sheet, row, "fuel_type"); fuel != "ev" {
			t.Fatalf("fuel_type = %v", fuel)
		}
	}
}

func TestExportKeepsToTheScope(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithSheets(t, recorder)
	ctx := client.Context()
	admin := fleetUser(t, ctx, "admin@fleet.test")
	coordinator := fleetUser(t, ctx, "coordinator@acme.test")

	client.ActingAs(&coordinator).Get("/admin/resources/vehicles/export/csv").AssertOK()

	sheet := recorder.last(t)
	want := indexTotal(t, client, &coordinator, "/admin/resources/vehicles")
	everyone := indexTotal(t, client, &admin, "/admin/resources/vehicles")
	if len(sheet.rows) != want || want >= everyone {
		t.Fatalf("%d rows, want the coordinator's %d of %d", len(sheet.rows), want, everyone)
	}
}

func TestExportLeavesOutRecordsTheViewPolicyRefuses(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithPanel(t, func(options *panel.Options) {
		options.Spreadsheets = recorder.spreadsheets()
		resources := slices.Clone(options.Resources)
		for index, definition := range resources {
			if definition.ResourceKey() != "vehicles" {
				continue
			}
			vehicles := admin.Vehicles
			vehicles.Policy.View = func(vehicle *models.Vehicle) auth.Ability[models.User] {
				if vehicle.ID == 1 {
					return func(context.Context, *models.User) error { return auth.Deny("hidden") }
				}

				return policies.ViewVehicle(vehicle)
			}
			resources[index] = vehicles
		}
		options.Resources = resources
	})
	user := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&user).Get("/admin/resources/vehicles/export/csv").AssertOK()

	ids := sheetIDs(t, recorder.last(t))
	if slices.Contains(ids, 1) || !slices.Contains(ids, 2) {
		t.Fatalf("ids = %v, want vehicle 2 but not vehicle 1", ids)
	}
}

func TestCSVExportDefusesFormulas(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithSheets(t, recorder)
	ctx := client.Context()
	admin := fleetUser(t, ctx, "admin@fleet.test")
	notes := map[int64]string{1: "=1+1", 2: "+cmd", 3: "-2", 4: "@sum", 5: "'quoted", 6: "plain"}
	for id, note := range notes {
		if _, err := model.Query[models.Vehicle]().WhereEq("id", id).Update(ctx, map[string]any{"notes": note}); err != nil {
			t.Fatal(err)
		}
	}

	client.ActingAs(&admin).Get("/admin/resources/vehicles/export/csv").AssertOK()
	csv := recorder.last(t)
	client.ActingAs(&admin).Get("/admin/resources/vehicles/export/xlsx").AssertOK()
	xlsx := recorder.last(t)

	want := map[int64]string{1: "'=1+1", 2: "'+cmd", 3: "'-2", 4: "'@sum", 5: "''quoted", 6: "plain"}
	for _, sheet := range []writtenSheet{csv, xlsx} {
		ids := sheetIDs(t, sheet)
		for id, note := range notes {
			expected := note
			if sheet.format == "csv" {
				expected = want[id]
			}
			if got := sheetColumn(t, sheet, sheet.rows[slices.Index(ids, id)], "notes"); got != expected {
				t.Fatalf("%s notes of vehicle %d = %q, want %q", sheet.format, id, got, expected)
			}
		}
	}
}

func TestExportNeedsTheIntegrationAndAKnownFormat(t *testing.T) {
	recorder := &sheetRecorder{}
	installed := clientWithSheets(t, recorder)
	admin := fleetUser(t, installed.Context(), "admin@fleet.test")

	installed.ActingAs(&admin).Get("/admin/resources/vehicles/export/ods").AssertNotFound()
	installed.ActingAs(&admin).Get("/admin/resources/nothing/export/csv").AssertNotFound()

	missing := clientWithoutSheets(t)
	user := fleetUser(t, missing.Context(), "admin@fleet.test")
	missing.ActingAs(&user).Get("/admin/resources/vehicles/export/csv").AssertNotFound()
}

func TestIndexPropsOfferExportOnlyWithTheIntegration(t *testing.T) {
	installed := clientWithSheets(t, &sheetRecorder{})
	admin := fleetUser(t, installed.Context(), "admin@fleet.test")
	missing := clientWithoutSheets(t)
	user := fleetUser(t, missing.Context(), "admin@fleet.test")

	with := visitPanelPage(t, installed.ActingAs(&admin), "/admin/resources/vehicles")
	without := visitPanelPage(t, missing.ActingAs(&user), "/admin/resources/vehicles")
	lens := visitPanelPage(t, installed.ActingAs(&admin), "/admin/resources/vehicles/lenses/high-mileage")

	if with.Props["export_url"] != "/admin/resources/vehicles/export" {
		t.Fatalf("export_url = %v", with.Props["export_url"])
	}
	for name, page := range map[string]inertiaPage{"without": without, "lens": lens} {
		if page.Props["export_url"] != nil || page.Props["import_url"] != nil {
			t.Fatalf("%s: export_url = %v, import_url = %v, want both null", name, page.Props["export_url"], page.Props["import_url"])
		}
	}
	validatePageProps(t, "resource-index", with.Props)
	validatePageProps(t, "resource-index", without.Props)
	if !strings.HasPrefix(with.Props["export_url"].(string), "/admin") {
		t.Fatal("export_url is outside the panel")
	}
}
