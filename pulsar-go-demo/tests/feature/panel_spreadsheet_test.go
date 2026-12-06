package feature_test

import (
	"bytes"
	"context"
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"testing"

	"go.laravel.com/laraveltest"
	"go.laravel.com/webtest"
	"panel.local/panel/spreadsheet"

	"app/models"
	"app/tests"
)

type exportedSheet struct {
	Headers []string `json:"headers"`
	Rows    [][]any  `json:"rows"`
}

func exportedVehicles(t *testing.T, client *laraveltest.Client, user *models.User, format string) (exportedSheet, []byte) {
	t.Helper()
	response := client.ActingAs(user).Get("/admin/resources/vehicles/export/" + format).AssertOK()
	content := []byte(response.Body)
	headers, rows, err := spreadsheet.New().Read(context.Background(), format, content)
	if err != nil {
		t.Fatalf("read the %s export: %v", format, err)
	}
	encoded, err := json.Marshal(exportedSheet{Headers: headers, Rows: rows})
	if err != nil {
		t.Fatal(err)
	}
	var sheet exportedSheet
	if err := json.Unmarshal(encoded, &sheet); err != nil {
		t.Fatal(err)
	}
	for index, row := range sheet.Rows {
		sheet.Rows[index] = normalizeTimestamps(row).([]any)
	}

	return sheet, content
}

func TestCSVExportMatchesTheSharedFixture(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	sheet, _ := exportedVehicles(t, client, &admin, "csv")

	path := filepath.Join("..", "..", "..", "conformance", "fixtures", "vehicles-export.json")
	if os.Getenv("PANEL_WRITE_FIXTURES") == "1" {
		encoded, err := json.MarshalIndent(sheet, "", "    ")
		if err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(path, append(encoded, '\n'), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	raw, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var want exportedSheet
	if err := json.Unmarshal(raw, &want); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(sheet, want) {
		t.Fatalf("export = %v\nwant %v", sheet, want)
	}
}

func TestExportsImportBackUnchanged(t *testing.T) {
	for _, format := range []string{"csv", "xlsx"} {
		client := tests.New(t).Seed("fleet")
		admin := fleetUser(t, client.Context(), "admin@fleet.test")
		before, content := exportedVehicles(t, client, &admin, format)

		toast := importToast(t, client, &admin, webtest.File{Field: "file", Name: "vehicles." + format, Content: content})

		after, _ := exportedVehicles(t, client, &admin, format)
		if toast != "Imported 12 vehicles." {
			t.Fatalf("%s: toast = %q", format, toast)
		}
		if !reflect.DeepEqual(before, after) {
			t.Fatalf("%s: export changed\nbefore %v\nafter  %v", format, before, after)
		}
	}
}

func TestXLSXImportCreatesACar(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	var file bytes.Buffer
	headers := []string{"year", "make", "model", "vin", "license_plate", "location_id", "mileage", "fuel_type", "seats"}
	row := []any{int64(2025), "Polestar", "2", "LPSVSEDEEML000001", "PLS-002", int64(1), int64(10), "ev", int64(5)}
	if err := spreadsheet.New().Write(context.Background(), "xlsx", &file, headers, [][]any{row}); err != nil {
		t.Fatal(err)
	}

	toast := importToast(t, client, &admin, webtest.File{Field: "file", Name: "new.xlsx", Content: file.Bytes()})

	vehicle, found := vehicleByVIN(t, client, "LPSVSEDEEML000001")
	if toast != "Imported 1 vehicle." || !found || vehicle.Year != 2025 || vehicle.Seats != 5 {
		t.Fatalf("toast %q, vehicle %+v", toast, vehicle)
	}
}
