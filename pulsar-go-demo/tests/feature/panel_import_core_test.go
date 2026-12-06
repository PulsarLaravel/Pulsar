package feature_test

import (
	"encoding/json"
	"errors"
	"slices"
	"strings"
	"testing"

	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"go.laravel.com/webtest"

	"app/models"
)

var importHeaders = []string{"id", "year", "make", "model", "vin", "license_plate", "location_id", "mileage", "fuel_type", "seats", "status", "updated_at"}

func newVehicleRow(vin, plate string) []any {
	return []any{nil, "2024", "Tesla", "Model 3", vin, plate, "1", "0", "ev", "5", "available", "2026-01-01T00:00:00Z"}
}

func csvUpload() webtest.File {
	return webtest.File{Field: "file", Name: "vehicles.csv", Content: []byte("id,make\n")}
}

func importAs(client *laraveltest.Client, user *models.User, files ...webtest.File) *webtest.Response {
	return client.ActingAs(user).WithHeader("Accept", "application/json").Upload("/admin/resources/vehicles/import", nil, files...)
}

func importProblems(t *testing.T, response *webtest.Response) []string {
	t.Helper()
	response.AssertUnprocessable()
	var answer struct {
		Errors map[string][]string `json:"errors"`
	}
	if err := json.Unmarshal([]byte(response.Body), &answer); err != nil {
		t.Fatalf("answer %s: %v", response.Body, err)
	}

	if len(answer.Errors["import"]) != 1 {
		t.Fatalf("import errors = %q, want one message", answer.Errors["import"])
	}

	return strings.Split(answer.Errors["import"][0], "\n")
}

func importToast(t *testing.T, client *laraveltest.Client, user *models.User, file webtest.File) string {
	t.Helper()
	client.ActingAs(user).WithoutRedirects().Upload("/admin/resources/vehicles/import", nil, file).AssertRedirect("/admin/resources/vehicles")
	response := withInertia(client.ActingAs(user)).Get("/admin/resources/vehicles").AssertOK()
	var payload struct {
		Flash map[string]any `json:"flash"`
	}
	if err := json.Unmarshal([]byte(response.Body), &payload); err != nil {
		t.Fatal(err)
	}
	toast, _ := payload.Flash["toast"].(string)

	return toast
}

func vehicleCount(t *testing.T, client *laraveltest.Client) int {
	t.Helper()
	count, err := model.Query[models.Vehicle]().Count(client.Context())
	if err != nil {
		t.Fatal(err)
	}

	return count
}

func vehicleByVIN(t *testing.T, client *laraveltest.Client, vin string) (models.Vehicle, bool) {
	t.Helper()
	vehicles, err := model.Query[models.Vehicle]().WhereEq("vin", vin).Get(client.Context())
	if err != nil {
		t.Fatal(err)
	}
	if len(vehicles) == 0 {
		return models.Vehicle{}, false
	}

	return vehicles[0], true
}

func findVehicle(t *testing.T, client *laraveltest.Client, id int64) models.Vehicle {
	t.Helper()
	vehicle, err := model.Query[models.Vehicle]().Find(client.Context(), id)
	if err != nil {
		t.Fatal(err)
	}

	return vehicle
}

func TestImportCreatesAndUpdatesRecords(t *testing.T) {
	recorder := &sheetRecorder{headers: importHeaders}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	original := findVehicle(t, client, 1)
	update := []any{int64(1), int64(original.Year), original.Make, original.Model, original.VIN, original.LicensePlate, int64(original.LocationID), float64(81234), original.FuelType, int64(original.Seats), "maintenance", "1999-01-01T00:00:00Z"}
	recorder.rows = [][]any{newVehicleRow("5YJ3E1EA7KF000001", "IMP-001"), update}

	toast := importToast(t, client, &admin, csvUpload())

	if toast != "Imported 2 vehicles." {
		t.Fatalf("toast = %q", toast)
	}
	created, found := vehicleByVIN(t, client, "5YJ3E1EA7KF000001")
	if !found || created.Make != "Tesla" || created.Year != 2024 || created.LocationID != 1 {
		t.Fatalf("created = %+v, found %v", created, found)
	}
	updated := findVehicle(t, client, 1)
	if updated.Mileage != 81234 || updated.Status != original.Status {
		t.Fatalf("updated mileage %d status %q, want 81234 and the old status %q", updated.Mileage, updated.Status, original.Status)
	}
}

func TestImportUpdatesOnlyTheGivenColumns(t *testing.T) {
	recorder := &sheetRecorder{headers: []string{"id", "mileage"}, rows: [][]any{{"1", "90000"}}}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	before := findVehicle(t, client, 1)

	toast := importToast(t, client, &admin, csvUpload())

	after := findVehicle(t, client, 1)
	if toast != "Imported 1 vehicle." || after.Mileage != 90000 || after.Make != before.Make || after.VIN != before.VIN {
		t.Fatalf("toast %q, vehicle %+v", toast, after)
	}
}

func TestImportReadsTypedAndEscapedCells(t *testing.T) {
	recorder := &sheetRecorder{headers: []string{" id ", "mileage", "notes"}, rows: [][]any{{float64(1), float64(45001), "'=1+1"}, {int64(2), "46000.0", "'-2"}}}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	importToast(t, client, &admin, csvUpload())

	first := findVehicle(t, client, 1)
	second := findVehicle(t, client, 2)
	if first.Mileage != 45001 || first.Notes != "=1+1" || second.Mileage != 46000 || second.Notes != "-2" {
		t.Fatalf("first %d %q, second %d %q", first.Mileage, first.Notes, second.Mileage, second.Notes)
	}
}

func TestXLSXImportKeepsTheLeadingQuote(t *testing.T) {
	recorder := &sheetRecorder{headers: []string{"id", "notes"}, rows: [][]any{{int64(1), "'quoted"}}}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	archive := webtest.File{Field: "file", Name: "vehicles.xlsx", Content: []byte("PK\x03\x04 rest of the archive")}

	importToast(t, client, &admin, archive)

	if notes := findVehicle(t, client, 1).Notes; notes != "'quoted" {
		t.Fatalf("notes = %q", notes)
	}
}

func TestImportSkipsEmptyRows(t *testing.T) {
	recorder := &sheetRecorder{headers: []string{"id", "mileage"}, rows: [][]any{{nil, ""}, {"1", "90001"}, {"", nil}}}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	if toast := importToast(t, client, &admin, csvUpload()); toast != "Imported 1 vehicle." {
		t.Fatalf("toast = %q", toast)
	}
}

func TestImportNamesEveryProblemRowAndSavesNothing(t *testing.T) {
	missingVIN := newVehicleRow("", "IMP-002")
	recorder := &sheetRecorder{headers: importHeaders, rows: [][]any{
		newVehicleRow("5YJ3E1EA7KF000001", "IMP-001"),
		missingVIN,
		{"1", "2020", "Volvo", "XC40", "YV1XZ16A1L1000001", "VOL-001", "1", "lots", "ev", "5", "", ""},
		newVehicleRow("5YJ3E1EA7KF000001", "IMP-003"),
	}}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	before := vehicleCount(t, client)
	original := findVehicle(t, client, 1)

	problems := importProblems(t, importAs(client, &admin, csvUpload()))

	want := []string{
		"Row 3: The vin field is required.",
		"Row 4: The mileage field must be a whole number.",
		"Row 5: The vin has already been taken.",
	}
	if !slices.Equal(problems, want) {
		t.Fatalf("problems = %q, want %q", problems, want)
	}
	if vehicleCount(t, client) != before || findVehicle(t, client, 1).Make != original.Make {
		t.Fatal("a failed import saved rows")
	}
}

func TestImportStopsListingAfterTwentyProblems(t *testing.T) {
	rows := [][]any{}
	for range 25 {
		rows = append(rows, []any{"1", "lots"})
	}
	recorder := &sheetRecorder{headers: []string{"id", "mileage"}, rows: rows}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	problems := importProblems(t, importAs(client, &admin, csvUpload()))

	if len(problems) != 21 || problems[0] != "Row 2: The mileage field must be a whole number." || problems[20] != "…and 5 more." {
		t.Fatalf("problems = %q", problems)
	}
}

func TestImportRefusesUnknownColumns(t *testing.T) {
	recorder := &sheetRecorder{headers: []string{"id", "mileage", "colour", "mileage"}, rows: [][]any{{"1", "5", "red", "6"}}}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	problems := importProblems(t, importAs(client, &admin, csvUpload()))

	want := []string{`The file has an unknown column "colour".`, `The file has a repeated column "mileage".`}
	if !slices.Equal(problems, want) {
		t.Fatalf("problems = %q, want %q", problems, want)
	}
}

func TestImportChecksTheFile(t *testing.T) {
	recorder := &sheetRecorder{headers: []string{"id", "mileage"}}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	many := [][]any{}
	for range 1001 {
		many = append(many, []any{"1", "5"})
	}
	cases := []struct {
		name    string
		files   []webtest.File
		rows    [][]any
		failure error
		want    string
	}{
		{"missing", nil, nil, nil, "The file field is required."},
		{"binary", []webtest.File{{Field: "file", Name: "vehicles.csv", Content: []byte{0xff, 0xfe, 0x00, 0x81}}}, nil, nil, "The file field must be a file of type: csv, xlsx."},
		{"large", []webtest.File{{Field: "file", Name: "vehicles.csv", Content: []byte(strings.Repeat("a", 5*1024*1024+1))}}, nil, nil, "The file field must not be greater than 5120 kilobytes."},
		{"unreadable", []webtest.File{csvUpload()}, nil, errors.New("broken"), "The file could not be read."},
		{"headers only", []webtest.File{csvUpload()}, nil, nil, "The file has no rows."},
		{"too many", []webtest.File{csvUpload()}, many, nil, "The file may not have more than 1000 rows."},
	}
	for _, check := range cases {
		recorder.rows = check.rows
		recorder.failure = check.failure

		problems := importProblems(t, importAs(client, &admin, check.files...))

		if !slices.Equal(problems, []string{check.want}) {
			t.Fatalf("%s: problems = %q, want %q", check.name, problems, check.want)
		}
	}
}

func TestImportKeepsToTheScopeAndPolicies(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithSheets(t, recorder)
	ctx := client.Context()
	admin := fleetUser(t, ctx, "admin@fleet.test")
	coordinator := fleetUser(t, ctx, "coordinator@acme.test")
	viewer := fleetUser(t, ctx, "robert@acme.test")
	everyone := rowsOf(t, visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles"))
	theirs := rowsOf(t, visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/vehicles"))
	outside := ""
	for _, row := range everyone {
		visible := slices.ContainsFunc(theirs, func(their map[string]any) bool { return their["id"] == row["id"] })
		if !visible {
			outside = itoa(int64(row["id"].(float64)))
			break
		}
	}
	if outside == "" {
		t.Fatal("every vehicle is in the coordinator's scope")
	}
	recorder.headers = []string{"id", "mileage"}
	recorder.rows = [][]any{{outside, "5"}}

	scoped := importProblems(t, importAs(client, &coordinator, csvUpload()))

	recorder.headers = importHeaders
	recorder.rows = [][]any{newVehicleRow("5YJ3E1EA7KF000009", "IMP-009")}
	refused := importProblems(t, importAs(client, &viewer, csvUpload()))

	if !slices.Equal(scoped, []string{"Row 2: The selected id is invalid."}) {
		t.Fatalf("scoped = %q", scoped)
	}
	if !slices.Equal(refused, []string{"Row 2: This action is unauthorized."}) {
		t.Fatalf("refused = %q", refused)
	}
}

func TestImportURLNeedsTheIntegrationAndCreate(t *testing.T) {
	installed := clientWithSheets(t, &sheetRecorder{})
	ctx := installed.Context()
	admin := fleetUser(t, ctx, "admin@fleet.test")
	viewer := fleetUser(t, ctx, "robert@acme.test")
	missing := clientWithoutSheets(t)
	user := fleetUser(t, missing.Context(), "admin@fleet.test")

	allowed := visitPanelPage(t, installed.ActingAs(&admin), "/admin/resources/vehicles")
	refused := visitPanelPage(t, installed.ActingAs(&viewer), "/admin/resources/vehicles")
	without := visitPanelPage(t, missing.ActingAs(&user), "/admin/resources/vehicles")

	if allowed.Props["import_url"] != "/admin/resources/vehicles/import" {
		t.Fatalf("import_url = %v", allowed.Props["import_url"])
	}
	if refused.Props["import_url"] != nil || without.Props["import_url"] != nil {
		t.Fatalf("import_url = %v and %v, want null", refused.Props["import_url"], without.Props["import_url"])
	}
	missing.ActingAs(&user).Upload("/admin/resources/vehicles/import", nil, csvUpload()).AssertNotFound()
}

func TestImportLogsActivityForEachRecord(t *testing.T) {
	recorder := &sheetRecorder{headers: importHeaders, rows: [][]any{newVehicleRow("5YJ3E1EA7KF000001", "IMP-001"), newVehicleRow("5YJ3E1EA7KF000002", "IMP-002")}}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	before := len(activityLog(t, client))

	importToast(t, client, &admin, csvUpload())

	created := 0
	for _, activity := range activityLog(t, client)[before:] {
		if activity.Event == "created" && activity.SubjectType == "vehicle" {
			created++
		}
	}
	if created != 2 {
		t.Fatalf("%d created activities, want 2", created)
	}
}

func TestEveryImportProblemReachesTheBrowser(t *testing.T) {
	recorder := &sheetRecorder{headers: []string{"id", "mileage"}, rows: [][]any{{"1", "lots"}, {"2", "many"}}}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	withInertia(client.ActingAs(&admin).WithoutRedirects().From("/admin/resources/vehicles")).Upload("/admin/resources/vehicles/import", nil, csvUpload())
	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles")

	errors, _ := page.Props["errors"].(map[string]any)
	want := "Row 2: The mileage field must be a whole number.\nRow 3: The mileage field must be a whole number."
	if errors["import"] != want {
		t.Fatalf("errors = %#v, want import %q", errors, want)
	}
}
