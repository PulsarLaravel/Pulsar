package feature_test

import (
	"context"
	"fmt"
	"net/url"
	"reflect"
	"slices"
	"strings"
	"testing"
	"time"

	spatietags "github.com/spatie/laravel-tags-go"
	laravel "go.laravel.com"
	"go.laravel.com/config"
	"go.laravel.com/crypt"
	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"panel.local/panel"

	"app/admin"
	"app/bootstrap"
	"app/models"
	"app/tests"
)

var vehicleIDsByMileage = []float64{7, 3, 11, 8, 1, 6, 9, 4, 12, 5, 2, 10}

func sortedVehicles(t *testing.T, client *laraveltest.Client, query string) inertiaPage {
	t.Helper()
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	return visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles"+query)
}

func reversed(ids []float64) []float64 {
	flipped := slices.Clone(ids)
	slices.Reverse(flipped)

	return flipped
}

// asType reads a decoded prop as T, failing the test, rather than panicking,
// when it is something else.
func asType[T any](t *testing.T, value any, what string) T {
	t.Helper()
	typed, ok := value.(T)
	if !ok {
		var zero T
		t.Fatalf("%s = %#v, want a %T", what, value, zero)
	}

	return typed
}

func fieldsOf(t *testing.T, page inertiaPage) []map[string]any {
	t.Helper()
	fields := []map[string]any{}
	for index, field := range asType[[]any](t, page.Props["fields"], "fields") {
		fields = append(fields, asType[map[string]any](t, field, fmt.Sprintf("fields[%d]", index)))
	}

	return fields
}

func sortableOf(t *testing.T, page inertiaPage, attribute string) any {
	t.Helper()
	fields := fieldsOf(t, page)
	for _, field := range fields {
		if field["attribute"] == attribute {
			return field["sortable"]
		}
	}
	t.Fatalf("no %q field in %v", attribute, fields)

	return nil
}

func sortProp(field, direction, label string, isDefault bool, defaultField, defaultDirection string) map[string]any {
	return map[string]any{
		"field": field, "direction": direction, "label": label, "default": isDefault,
		"default_field": defaultField, "default_direction": defaultDirection,
	}
}

// relationIndexSchema names a relation card's props within field.schema.json.
const relationIndexSchema = "field#/$defs/relationIndex"

var newestFirstSort = sortProp("id", "desc", "Newest first", true, "id", "desc")

func assertSort(t *testing.T, got any, want map[string]any) {
	t.Helper()
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("sort = %#v, want %#v", got, want)
	}
}

func TestIndexSortsByAColumnBothWays(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	ascending := sortedVehicles(t, client, "?sort=mileage&direction=asc")
	if ids := rowIDsOf(rowsOf(t, ascending)); !slices.Equal(ids, vehicleIDsByMileage) {
		t.Fatalf("ascending rows = %v, want %v", ids, vehicleIDsByMileage)
	}
	assertSort(t, ascending.Props["sort"], sortProp("mileage", "asc", "Mileage", false, "id", "desc"))
	validatePageProps(t, "resource-index", ascending.Props)

	descending := sortedVehicles(t, client, "?sort=mileage&direction=desc")
	if ids := rowIDsOf(rowsOf(t, descending)); !slices.Equal(ids, reversed(vehicleIDsByMileage)) {
		t.Fatalf("descending rows = %v, want %v", ids, reversed(vehicleIDsByMileage))
	}
	assertSort(t, descending.Props["sort"], sortProp("mileage", "desc", "Mileage", false, "id", "desc"))
}

func TestIndexWithoutASortIsNewestFirstAndSaysSo(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	page := sortedVehicles(t, client, "")

	assertSort(t, page.Props["sort"], newestFirstSort)
	validatePageProps(t, "resource-index", page.Props)
	if ids := rowIDsOf(rowsOf(t, page)); !slices.Equal(ids, []float64{12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1}) {
		t.Fatalf("rows = %v, want newest first", ids)
	}
	for attribute, want := range map[string]bool{"make": true, "mileage": true, "location_id": true, "status": true} {
		if got := sortableOf(t, page, attribute); got != want {
			t.Fatalf("%s sortable = %v, want %v", attribute, got, want)
		}
	}
}

func TestBelongsToSortsByItsForeignKey(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	page := sortedVehicles(t, client, "?sort=location_id&direction=asc")

	want := []float64{2, 1, 3, 5, 4, 7, 6, 8, 9, 10, 12, 11}
	if ids := rowIDsOf(rowsOf(t, page)); !slices.Equal(ids, want) {
		t.Fatalf("rows = %v, want by location then newest first: %v", ids, want)
	}
}

func TestSortsThatAreNotAllowedAreIgnored(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	newestFirst := []float64{12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1}

	for name, query := range map[string]url.Values{
		"undeclared column":               {"sort": {"password"}, "direction": {"asc"}},
		"the id column":                   {"sort": {"id"}, "direction": {"asc"}},
		"hidden from the index":           {"sort": {"vin"}, "direction": {"asc"}},
		"no column":                       {"sort": {"reservations"}, "direction": {"asc"}},
		"missing direction":               {"sort": {"mileage"}},
		"unknown direction":               {"sort": {"mileage"}, "direction": {"up"}},
		"injection through the field":     {"sort": {"id;drop table vehicles"}, "direction": {"asc"}},
		"injection through the direction": {"sort": {"mileage"}, "direction": {"asc;--"}},
	} {
		t.Run(name, func(t *testing.T) {
			page := sortedVehicles(t, client, "?"+query.Encode())

			assertSort(t, page.Props["sort"], newestFirstSort)
			if ids := rowIDsOf(rowsOf(t, page)); !slices.Equal(ids, newestFirst) {
				t.Fatalf("rows = %v, want the default order", ids)
			}
		})
	}
	count, err := model.Query[models.Vehicle]().Count(client.Context())
	if err != nil || count != 12 {
		t.Fatalf("vehicles = %d, %v; the table should be untouched", count, err)
	}
}

func TestAFieldTurnedUnsortableIsIgnored(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) {
		for index, definition := range options.Resources {
			if definition.ResourceKey() != "vehicles" {
				continue
			}
			vehicles := admin.Vehicles
			vehicles.Fields = slices.Clone(vehicles.Fields)
			for position, field := range vehicles.Fields {
				if field.Attribute() == "mileage" {
					vehicles.Fields[position] = field.Sortable(false)
				}
			}
			options.Resources[index] = vehicles
		}
	})

	page := sortedVehicles(t, client, "?sort=mileage&direction=asc")

	assertSort(t, page.Props["sort"], newestFirstSort)
	if ids := rowIDsOf(rowsOf(t, page)); !slices.Equal(ids, []float64{12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1}) {
		t.Fatalf("rows = %v, want the default order", ids)
	}
	if sortable := sortableOf(t, page, "mileage"); sortable != false {
		t.Fatalf("mileage sortable = %v, want false", sortable)
	}
}

func TestSortingByARepeatedValueNeverRepeatsARowAcrossPages(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	for index := range 30 {
		vehicle := models.Vehicle{
			LocationID: 1, Year: 2024, Make: "Volvo", Model: "XC90",
			VIN:          fmt.Sprintf("SORT%013d", index),
			LicensePlate: fmt.Sprintf("SORT-%04d", index),
			FuelType:     "gas", Color: "#1e3a8a", Mileage: 1, Seats: 5, Status: "available",
		}
		if err := model.Create(client.Context(), &vehicle); err != nil {
			t.Fatal(err)
		}
	}

	first := rowsOf(t, sortedVehicles(t, client, "?sort=status&direction=asc"))
	second := rowsOf(t, sortedVehicles(t, client, "?sort=status&direction=asc&page=2"))

	rows := append(first, second...)
	if len(rows) != 42 {
		t.Fatalf("%d rows across both pages, want 42", len(rows))
	}
	seen := map[any]bool{}
	previous := ""
	for _, row := range rows {
		if seen[row["id"]] {
			t.Fatalf("vehicle %v is on both pages", row["id"])
		}
		seen[row["id"]] = true
		status := asType[string](t, asType[map[string]any](t, row["values"], "values")["status"], "status")
		if status < previous {
			t.Fatalf("status %q follows %q", status, previous)
		}
		previous = status
	}
	if asType[float64](t, first[0]["id"], "id") <= asType[float64](t, first[1]["id"], "id") {
		t.Fatalf("equal statuses should be newest first, got %v then %v", first[0]["id"], first[1]["id"])
	}
}

func TestSortingKeepsTheSearchAndFilters(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	page := sortedVehicles(t, client, "?search=a&filter_status=available&sort=mileage&direction=desc")

	ids := rowIDsOf(rowsOf(t, page))
	unsorted := rowIDsOf(rowsOf(t, sortedVehicles(t, client, "?search=a&filter_status=available")))
	if len(ids) == 0 || len(ids) != len(unsorted) {
		t.Fatalf("sorted rows = %v, unsorted = %v; sorting should not change which rows show", ids, unsorted)
	}
	want := slices.DeleteFunc(reversed(vehicleIDsByMileage), func(id float64) bool { return !slices.Contains(unsorted, id) })
	if !slices.Equal(ids, want) {
		t.Fatalf("rows = %v, want %v", ids, want)
	}
}

func TestLensSortReplacesTheLensOrder(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	acting := client.ActingAs(&admin)

	own := visitPanelPage(t, acting, "/admin/resources/vehicles/lenses/high-mileage")
	if ids := rowIDsOf(rowsOf(t, own)); !slices.Equal(ids, []float64{10, 2}) {
		t.Fatalf("rows = %v, want the lens's mileage order", ids)
	}
	assertSort(t, own.Props["sort"], sortProp("mileage", "desc", "Mileage", true, "mileage", "desc"))
	validatePageProps(t, "lens", own.Props)

	sorted := visitPanelPage(t, acting, "/admin/resources/vehicles/lenses/high-mileage?sort=mileage&direction=asc")
	if ids := rowIDsOf(rowsOf(t, sorted)); !slices.Equal(ids, []float64{2, 10}) {
		t.Fatalf("rows = %v, want lowest mileage first", ids)
	}
	assertSort(t, sorted.Props["sort"], sortProp("mileage", "asc", "Mileage", false, "mileage", "desc"))
	validatePageProps(t, "lens", sorted.Props)

	offLens := visitPanelPage(t, acting, "/admin/resources/vehicles/lenses/high-mileage?sort=status&direction=asc")
	if ids := rowIDsOf(rowsOf(t, offLens)); !slices.Equal(ids, []float64{10, 2}) {
		t.Fatalf("rows = %v; a field the lens doesn't show can't sort it", ids)
	}
	assertSort(t, offLens.Props["sort"], sortProp("mileage", "desc", "Mileage", true, "mileage", "desc"))
}

func TestRelationCardSortsWithItsOwnParams(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	acting := client.ActingAs(&admin)

	plain := relationOf(t, acting, "/admin/resources/locations/1", "vehicles")
	if ids := rowIDs(plain); !slices.Equal(ids, []float64{2, 1}) {
		t.Fatalf("rows = %v, want newest first", ids)
	}
	assertSort(t, plain["sort"], newestFirstSort)
	validatePageProps(t, relationIndexSchema, plain)

	sorted := relationOf(t, acting, "/admin/resources/locations/1?vehicles_sort=mileage&vehicles_direction=asc", "vehicles")
	if ids := rowIDs(sorted); !slices.Equal(ids, []float64{1, 2}) {
		t.Fatalf("rows = %v, want lowest mileage first", ids)
	}
	assertSort(t, sorted["sort"], sortProp("mileage", "asc", "Mileage", false, "id", "desc"))
	validatePageProps(t, relationIndexSchema, sorted)

	for _, query := range []string{"?sort=mileage&direction=asc", "?vehicles_sort=location_id&vehicles_direction=asc", "?vehicles_sort=password&vehicles_direction=asc"} {
		ignored := relationOf(t, acting, "/admin/resources/locations/1"+query, "vehicles")
		if ids := rowIDs(ignored); !slices.Equal(ids, []float64{2, 1}) {
			t.Fatalf("%s: rows = %v, want the default order", query, ids)
		}
		assertSort(t, ignored["sort"], newestFirstSort)
	}
}

func TestExportFollowsTheSort(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).Get("/admin/resources/vehicles/export/csv?sort=mileage&direction=asc").AssertOK()
	want := []int64{}
	for _, id := range vehicleIDsByMileage {
		want = append(want, int64(id))
	}
	if ids := sheetIDs(t, recorder.last(t)); !slices.Equal(ids, want) {
		t.Fatalf("exported ids = %v, want %v", ids, want)
	}

	client.ActingAs(&admin).Get("/admin/resources/vehicles/export/csv?sort=vin&direction=asc").AssertOK()
	if ids := sheetIDs(t, recorder.last(t)); !slices.Equal(ids, []int64{12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1}) {
		t.Fatalf("exported ids = %v, want the default order for a field the index doesn't show", ids)
	}
}

func TestTranslatableFieldsDoNotSort(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	acting := client.ActingAs(&admin)

	detail := visitPanelPage(t, acting, "/admin/resources/locations/1")
	if sortable := sortableOf(t, detail, "pickup_instructions"); sortable != false {
		t.Fatalf("pickup_instructions sortable = %v, want false", sortable)
	}

	plain := visitPanelPage(t, acting, "/admin/resources/locations")
	sorted := visitPanelPage(t, acting, "/admin/resources/locations?sort=pickup_instructions&direction=asc")
	assertSort(t, sorted.Props["sort"], newestFirstSort)
	if ids, want := rowIDsOf(rowsOf(t, sorted)), rowIDsOf(rowsOf(t, plain)); !slices.Equal(ids, want) {
		t.Fatalf("rows = %v, want the default order %v", ids, want)
	}
}

func TestUserTitleDoesNotSort(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	acting := client.ActingAs(&admin)

	plain := visitPanelPage(t, acting, "/admin/resources/users")
	if sortable := sortableOf(t, plain, "title"); sortable != false {
		t.Fatalf("title sortable = %v, want false", sortable)
	}
	if sortable := sortableOf(t, plain, "name"); sortable != true {
		t.Fatalf("name sortable = %v, want true", sortable)
	}

	sorted := visitPanelPage(t, acting, "/admin/resources/users?sort=title&direction=asc")
	assertSort(t, sorted.Props["sort"], newestFirstSort)
	if ids, want := rowIDsOf(rowsOf(t, sorted)), rowIDsOf(rowsOf(t, plain)); !slices.Equal(ids, want) {
		t.Fatalf("rows = %v, want the default order %v", ids, want)
	}
}

func TestEveryOtherColumnOnTheVehiclesIndexSorts(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	page := sortedVehicles(t, client, "")

	attributes := []string{}
	for _, field := range fieldsOf(t, page) {
		attribute := asType[string](t, field["attribute"], "attribute")
		attributes = append(attributes, attribute)
		if sortable := asType[bool](t, field["sortable"], attribute+" sortable"); !sortable {
			t.Errorf("%s sortable = false, want true", attribute)
		}
	}
	if want := []string{"year", "make", "model", "license_plate", "location_id", "mileage", "fuel_type", "status", "updated_at"}; !slices.Equal(attributes, want) {
		t.Fatalf("index columns = %v, want %v", attributes, want)
	}
}

// The scope hides the Teslas and lists by licence plate. Plates run FLT-0001
// upward, so its order is oldest first: unlike both newest first and any
// mileage order. Scopes never order, so the plate order must never show.
func clientWithAnOrderedScope(t *testing.T, recorder *sheetRecorder) *laraveltest.Client {
	t.Helper()

	return clientWithPanel(t, func(options *panel.Options) {
		options.Spreadsheets = recorder.spreadsheets()
		for index, definition := range options.Resources {
			if definition.ResourceKey() != "vehicles" {
				continue
			}
			vehicles := admin.Vehicles
			fleetScope := vehicles.Scope
			vehicles.Scope = func(ctx context.Context, as *models.User, query *model.Builder[models.Vehicle]) (*model.Builder[models.Vehicle], error) {
				query, err := fleetScope(ctx, as, query)
				if err != nil {
					return nil, err
				}

				return query.Where("make", "!=", "Tesla").OrderBy("license_plate"), nil
			}
			options.Resources[index] = vehicles
		}
	})
}

func TestAScopesOrderIsAlwaysReplaced(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithAnOrderedScope(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	acting := client.ActingAs(&admin)
	newestFirst := []float64{12, 11, 10, 8, 7, 6, 5, 4, 2, 1}
	byMileageDesc := []float64{10, 2, 5, 12, 4, 6, 1, 8, 11, 7}

	unsorted := sortedVehicles(t, client, "")
	plain := rowIDsOf(rowsOf(t, unsorted))
	if !slices.Equal(plain, newestFirst) {
		t.Errorf("unsorted rows = %v, want the default newest first %v, not the scope's plate order", plain, newestFirst)
	}
	assertSort(t, unsorted.Props["sort"], newestFirstSort)
	sorted := rowIDsOf(rowsOf(t, sortedVehicles(t, client, "?sort=mileage&direction=desc")))
	if !slices.Equal(sorted, byMileageDesc) {
		t.Errorf("sorted rows = %v, want highest mileage first %v", sorted, byMileageDesc)
	}
	if !slices.Equal(slices.Sorted(slices.Values(sorted)), slices.Sorted(slices.Values(plain))) {
		t.Errorf("sorted rows = %v, unsorted = %v; sorting should not change which rows show", sorted, plain)
	}

	lens := "/admin/resources/vehicles/lenses/high-mileage"
	if ids := rowIDsOf(rowsOf(t, visitPanelPage(t, acting, lens))); !slices.Equal(ids, []float64{10, 2}) {
		t.Errorf("lens rows = %v, want the lens's mileage desc, not the scope's plate order", ids)
	}
	if ids := rowIDsOf(rowsOf(t, visitPanelPage(t, acting, lens+"?sort=mileage&direction=desc"))); !slices.Equal(ids, []float64{10, 2}) {
		t.Errorf("sorted lens rows = %v, want highest mileage first", ids)
	}

	location := "/admin/resources/locations/1"
	if ids := rowIDs(relationOf(t, acting, location, "vehicles")); !slices.Equal(ids, []float64{2, 1}) {
		t.Errorf("relation rows = %v, want newest first, not the scope's plate order", ids)
	}
	if ids := rowIDs(relationOf(t, acting, location+"?vehicles_sort=mileage&vehicles_direction=desc", "vehicles")); !slices.Equal(ids, []float64{2, 1}) {
		t.Errorf("sorted relation rows = %v, want highest mileage first", ids)
	}

	client.ActingAs(&admin).Get("/admin/resources/vehicles/export/csv").AssertOK()
	if ids := sheetIDs(t, recorder.last(t)); !slices.Equal(ids, []int64{12, 11, 10, 8, 7, 6, 5, 4, 2, 1}) {
		t.Errorf("exported ids = %v, want newest first, not the scope's plate order", ids)
	}
	client.ActingAs(&admin).Get("/admin/resources/vehicles/export/csv?sort=mileage&direction=desc").AssertOK()
	if ids := sheetIDs(t, recorder.last(t)); !slices.Equal(ids, []int64{10, 2, 5, 12, 4, 6, 1, 8, 11, 7}) {
		t.Errorf("sorted exported ids = %v, want highest mileage first", ids)
	}
}

// The scope joins vehicles to themselves, so every column name is on two
// tables and only a qualified column reads.
func clientWithASelfJoiningScope(t *testing.T, recorder *sheetRecorder) *laraveltest.Client {
	t.Helper()

	return clientWithPanel(t, func(options *panel.Options) {
		options.Spreadsheets = recorder.spreadsheets()
		for index, definition := range options.Resources {
			if definition.ResourceKey() != "vehicles" {
				continue
			}
			vehicles := admin.Vehicles
			fleetScope := vehicles.Scope
			vehicles.Scope = func(ctx context.Context, as *models.User, query *model.Builder[models.Vehicle]) (*model.Builder[models.Vehicle], error) {
				query, err := fleetScope(ctx, as, query)
				if err != nil {
					return nil, err
				}

				return query.Join("vehicles as twins", "twins.id", "=", "vehicles.id"), nil
			}
			options.Resources[index] = vehicles
		}
	})
}

func TestSortFilterAndSearchQualifyTheirColumns(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithASelfJoiningScope(t, recorder)
	ctx := client.Context()
	admin := fleetUser(t, ctx, "admin@fleet.test")
	acting := client.ActingAs(&admin)
	wifi, err := spatietags.From(ctx).Find(ctx, "Wi-Fi", spatietags.Selection{Type: ptr("features")})
	if err != nil {
		t.Fatal(err)
	}

	for _, check := range []struct {
		query string
		want  []float64
	}{
		{"?sort=mileage&direction=asc", vehicleIDsByMileage},
		{"?filter_status=maintenance", []float64{4}},
		{"?filter_location_id=1", []float64{2, 1}},
		{"?filter_fuel_type=ev", []float64{9, 3}},
		{"?filter_feature=" + itoa(wifi.ID), []float64{6, 2, 1}},
		{"?filter_available_from=2026-12-07&filter_available_to=2026-12-08&sort=mileage&direction=asc", nil},
		{"?search=audi&sort=mileage&direction=desc", []float64{12, 7}},
	} {
		response := acting.
			WithHeader("X-Inertia", "true").
			WithHeader("X-Inertia-Version", panel.AssetVersion()).
			Get("/admin/resources/vehicles" + check.query)
		if response.Status != 200 {
			t.Errorf("%s answered %d: %.300s", check.query, response.Status, response.Body)
			continue
		}
		if check.want == nil {
			continue
		}
		if ids := rowIDsOf(rowsOf(t, visitPanelPage(t, acting, "/admin/resources/vehicles"+check.query))); !slices.Equal(ids, check.want) {
			t.Errorf("%s: rows = %v, want %v", check.query, ids, check.want)
		}
	}

	if ids := rowIDs(relationOf(t, acting, "/admin/resources/locations/1?vehicles_sort=mileage&vehicles_direction=asc&vehicles_search=a", "vehicles")); !slices.Equal(ids, []float64{1, 2}) {
		t.Errorf("relation rows = %v, want lowest mileage first", ids)
	}
	if ids := rowIDsOf(rowsOf(t, visitPanelPage(t, acting, "/admin/resources/vehicles/lenses/high-mileage?sort=mileage&direction=asc"))); !slices.Equal(ids, []float64{2, 10}) {
		t.Errorf("lens rows = %v, want lowest mileage first", ids)
	}
	client.ActingAs(&admin).Get("/admin/resources/vehicles/export/csv?search=audi&sort=mileage&direction=asc").AssertOK()
	if ids := sheetIDs(t, recorder.last(t)); !slices.Equal(ids, []int64{7, 12}) {
		t.Errorf("exported ids = %v, want the Audis, lowest mileage first", ids)
	}
}

func TestARepeatedParamTakesItsFirstValue(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithSheets(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	acting := client.ActingAs(&admin)

	for _, check := range []struct {
		query string
		want  []float64
	}{
		{"?sort=mileage&sort=year&direction=asc&direction=desc", vehicleIDsByMileage},
		{"?search=audi&search=tesla", []float64{12, 7}},
		{"?filter_status=maintenance&filter_status=out", []float64{4}},
		{"?page=1&page=2", []float64{12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1}},
	} {
		page := visitPanelPage(t, acting, "/admin/resources/vehicles"+check.query)
		if ids := rowIDsOf(rowsOf(t, page)); !slices.Equal(ids, check.want) {
			t.Errorf("%s: rows = %v, want %v", check.query, ids, check.want)
		}
	}

	lens := visitPanelPage(t, acting, "/admin/resources/vehicles/lenses/high-mileage?sort=mileage&sort=year&direction=asc&direction=desc")
	if ids := rowIDsOf(rowsOf(t, lens)); !slices.Equal(ids, []float64{2, 10}) {
		t.Errorf("lens rows = %v, want lowest mileage first", ids)
	}
	relation := relationOf(t, acting, "/admin/resources/locations/1?vehicles_sort=mileage&vehicles_sort=status&vehicles_direction=asc&vehicles_direction=desc", "vehicles")
	if ids := rowIDs(relation); !slices.Equal(ids, []float64{1, 2}) {
		t.Errorf("relation rows = %v, want lowest mileage first", ids)
	}
	client.ActingAs(&admin).Get("/admin/resources/vehicles/export/csv?sort=mileage&sort=year&direction=asc&direction=desc").AssertOK()
	want := []int64{}
	for _, id := range vehicleIDsByMileage {
		want = append(want, int64(id))
	}
	if ids := sheetIDs(t, recorder.last(t)); !slices.Equal(ids, want) {
		t.Errorf("exported ids = %v, want lowest mileage first", ids)
	}
}

func TestATenantSortsOnlyTheirOwnRows(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithSheets(t, recorder)
	coordinator := actingAsFleetUser(t, client, "coordinator@acme.test")
	vehicles := "/admin/resources/vehicles"

	descending := visitPanelPage(t, coordinator, vehicles+"?sort=mileage&direction=desc")
	if ids := rowIDsOf(rowsOf(t, descending)); !slices.Equal(ids, []float64{2, 5, 4, 1, 3}) {
		t.Errorf("rows = %v, want Acme's vehicles, highest mileage first", ids)
	}
	if total := asType[map[string]any](t, descending.Props["pagination"], "pagination")["total"]; total != float64(5) {
		t.Errorf("total = %v, want 5", total)
	}

	ascending := visitPanelPage(t, coordinator, vehicles+"?sort=mileage&direction=asc")
	if ids := rowIDsOf(rowsOf(t, ascending)); !slices.Equal(ids, []float64{3, 1, 4, 5, 2}) {
		t.Errorf("rows = %v, want Acme's vehicles, lowest mileage first", ids)
	}

	lens := visitPanelPage(t, coordinator, vehicles+"/lenses/high-mileage?sort=mileage&direction=asc")
	if ids := rowIDsOf(rowsOf(t, lens)); !slices.Equal(ids, []float64{2}) {
		t.Errorf("lens rows = %v, want only Acme's high-mileage vehicle, not Initech's", ids)
	}

	coordinator.Get(vehicles + "/export/csv?sort=mileage&direction=desc").AssertOK()
	if ids := sheetIDs(t, recorder.last(t)); !slices.Equal(ids, []int64{2, 5, 4, 1, 3}) {
		t.Errorf("exported ids = %v, want Acme's vehicles, highest mileage first", ids)
	}
}

// clientWithChangedVehicles boots the panel with the vehicles resource changed for
// one test, such as a declared default order.
func clientWithChangedVehicles(t *testing.T, recorder *sheetRecorder, change func(*panel.Resource[models.Vehicle, models.User])) *laraveltest.Client {
	t.Helper()

	return clientWithPanel(t, func(options *panel.Options) {
		options.Spreadsheets = recorder.spreadsheets()
		changeVehicles(options, change)
	})
}

func changeVehicles(options *panel.Options, change func(*panel.Resource[models.Vehicle, models.User])) {
	for index, definition := range options.Resources {
		if definition.ResourceKey() != "vehicles" {
			continue
		}
		vehicles := admin.Vehicles
		vehicles.Lenses = slices.Clone(vehicles.Lenses)
		change(&vehicles)
		options.Resources[index] = vehicles
	}
}

func vehicleIndex(t *testing.T, client *laraveltest.Client, path string) inertiaPage {
	t.Helper()
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	return visitPanelPage(t, client.ActingAs(&admin), path)
}

func TestAResourceDefaultOrdersItsIndex(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithChangedVehicles(t, recorder, func(vehicles *panel.Resource[models.Vehicle, models.User]) {
		vehicles.OrderBy = []panel.Order{panel.Asc("make")}
	})
	byMake := []float64{12, 7, 8, 4, 10, 6, 2, 11, 5, 1, 9, 3}

	page := vehicleIndex(t, client, "/admin/resources/vehicles")
	if ids := rowIDsOf(rowsOf(t, page)); !slices.Equal(ids, byMake) {
		t.Fatalf("rows = %v, want by make, then newest first: %v", ids, byMake)
	}
	assertSort(t, page.Props["sort"], sortProp("make", "asc", "Make", true, "make", "asc"))
	validatePageProps(t, "resource-index", page.Props)

	chosen := vehicleIndex(t, client, "/admin/resources/vehicles?sort=mileage&direction=desc")
	if ids := rowIDsOf(rowsOf(t, chosen)); !slices.Equal(ids, reversed(vehicleIDsByMileage)) {
		t.Fatalf("rows = %v, want highest mileage first: %v", ids, reversed(vehicleIDsByMileage))
	}
	assertSort(t, chosen.Props["sort"], sortProp("mileage", "desc", "Mileage", false, "make", "asc"))
	validatePageProps(t, "resource-index", chosen.Props)

	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).Get("/admin/resources/vehicles/export/csv").AssertOK()
	want := []int64{}
	for _, id := range byMake {
		want = append(want, int64(id))
	}
	if ids := sheetIDs(t, recorder.last(t)); !slices.Equal(ids, want) {
		t.Fatalf("exported ids = %v, want the default order %v", ids, want)
	}
}

// createdInMileageOrder spreads the seeded vehicles' created_at by mileage, so
// newest created is highest mileage: an order unlike any by id.
func createdInMileageOrder(t *testing.T, client *laraveltest.Client) {
	t.Helper()
	ctx := client.Context()
	vehicles, err := model.Query[models.Vehicle]().Get(ctx)
	if err != nil {
		t.Fatal(err)
	}
	start := time.Date(2026, 1, 1, 0, 0, 0, 0, time.UTC)
	for _, vehicle := range vehicles {
		created := start.Add(time.Duration(vehicle.Mileage) * time.Minute)
		if _, err := model.Query[models.Vehicle]().WhereEq("id", vehicle.ID).Update(ctx, map[string]any{"created_at": created}); err != nil {
			t.Fatal(err)
		}
	}
}

func TestAResourceDefaultOnAHiddenColumnIsNamed(t *testing.T) {
	for name, check := range map[string]struct {
		order panel.Order
		want  map[string]any
		rows  []float64
	}{
		"a field hidden from the index": {panel.Asc("vin"), sortProp("vin", "asc", "VIN", true, "vin", "asc"), []float64{2, 6, 10, 3, 9, 7, 12, 4, 8, 1, 5, 11}},
		"a column with no field":        {panel.Desc("created_at"), sortProp("created_at", "desc", "Created at", true, "created_at", "desc"), reversed(vehicleIDsByMileage)},
	} {
		t.Run(name, func(t *testing.T) {
			client := clientWithChangedVehicles(t, &sheetRecorder{}, func(vehicles *panel.Resource[models.Vehicle, models.User]) {
				vehicles.OrderBy = []panel.Order{check.order}
			})
			createdInMileageOrder(t, client)

			page := vehicleIndex(t, client, "/admin/resources/vehicles")

			if ids := rowIDsOf(rowsOf(t, page)); !slices.Equal(ids, check.rows) {
				t.Fatalf("rows = %v, want %v", ids, check.rows)
			}
			assertSort(t, page.Props["sort"], check.want)
			for _, field := range fieldsOf(t, page) {
				if field["attribute"] == check.want["field"] {
					t.Fatalf("%v is an index column; the test wants a hidden one", field["attribute"])
				}
			}
			validatePageProps(t, "resource-index", page.Props)
		})
	}
}

func TestOldestFirstIsNamedAndOrdersByIDOnce(t *testing.T) {
	client := clientWithChangedVehicles(t, &sheetRecorder{}, func(vehicles *panel.Resource[models.Vehicle, models.User]) {
		vehicles.OrderBy = []panel.Order{panel.Asc("id")}
	})

	page := vehicleIndex(t, client, "/admin/resources/vehicles")

	if ids := rowIDsOf(rowsOf(t, page)); !slices.Equal(ids, []float64{1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12}) {
		t.Fatalf("rows = %v, want oldest first", ids)
	}
	assertSort(t, page.Props["sort"], sortProp("id", "asc", "Oldest first", true, "id", "asc"))
	validatePageProps(t, "resource-index", page.Props)
}

func TestALensDefaultOverridesTheResourceDefault(t *testing.T) {
	client := clientWithChangedVehicles(t, &sheetRecorder{}, func(vehicles *panel.Resource[models.Vehicle, models.User]) {
		vehicles.OrderBy = []panel.Order{panel.Asc("mileage")}
	})
	lens := "/admin/resources/vehicles/lenses/high-mileage"

	own := vehicleIndex(t, client, lens)
	if ids := rowIDsOf(rowsOf(t, own)); !slices.Equal(ids, []float64{10, 2}) {
		t.Fatalf("rows = %v, want the lens's mileage desc, not the resource's mileage asc", ids)
	}
	assertSort(t, own.Props["sort"], sortProp("mileage", "desc", "Mileage", true, "mileage", "desc"))
	validatePageProps(t, "lens", own.Props)

	// License plates put 2 before 10: unlike the lens's mileage desc (10, 2)
	// and the tie a year sort would leave to the id tiebreak.
	chosen := vehicleIndex(t, client, lens+"?sort=license_plate&direction=asc")
	if ids := rowIDsOf(rowsOf(t, chosen)); !slices.Equal(ids, []float64{2, 10}) {
		t.Fatalf("rows = %v, want by plate, overriding both defaults", ids)
	}
	assertSort(t, chosen.Props["sort"], sortProp("license_plate", "asc", "License plate", false, "mileage", "desc"))
	validatePageProps(t, "lens", chosen.Props)
}

func TestALensWithoutAnOrderUsesTheResourceDefault(t *testing.T) {
	client := clientWithChangedVehicles(t, &sheetRecorder{}, func(vehicles *panel.Resource[models.Vehicle, models.User]) {
		vehicles.OrderBy = []panel.Order{panel.Asc("mileage")}
		lens := slices.IndexFunc(vehicles.Lenses, func(lens panel.Lens[models.Vehicle, models.User]) bool { return lens.Key == "high-mileage" })
		if lens < 0 {
			t.Fatal("no high-mileage lens")
		}
		vehicles.Lenses[lens].OrderBy = nil
	})

	page := vehicleIndex(t, client, "/admin/resources/vehicles/lenses/high-mileage")

	if ids := rowIDsOf(rowsOf(t, page)); !slices.Equal(ids, []float64{2, 10}) {
		t.Fatalf("rows = %v, want the resource's mileage asc", ids)
	}
	assertSort(t, page.Props["sort"], sortProp("mileage", "asc", "Mileage", true, "mileage", "asc"))
	validatePageProps(t, "lens", page.Props)
}

func TestARelationCardUsesTheRelatedDefault(t *testing.T) {
	client := clientWithChangedVehicles(t, &sheetRecorder{}, func(vehicles *panel.Resource[models.Vehicle, models.User]) {
		vehicles.OrderBy = []panel.Order{panel.Desc("make")}
	})
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	acting := client.ActingAs(&admin)

	plain := relationOf(t, acting, "/admin/resources/locations/1", "vehicles")
	if ids := rowIDs(plain); !slices.Equal(ids, []float64{1, 2}) {
		t.Fatalf("rows = %v, want Mercedes-Benz before Cadillac", ids)
	}
	assertSort(t, plain["sort"], sortProp("make", "desc", "Make", true, "make", "desc"))
	validatePageProps(t, relationIndexSchema, plain)

	chosen := relationOf(t, acting, "/admin/resources/locations/1?vehicles_sort=mileage&vehicles_direction=desc", "vehicles")
	if ids := rowIDs(chosen); !slices.Equal(ids, []float64{2, 1}) {
		t.Fatalf("rows = %v, want highest mileage first", ids)
	}
	assertSort(t, chosen["sort"], sortProp("mileage", "desc", "Mileage", false, "make", "desc"))
	validatePageProps(t, relationIndexSchema, chosen)
}

// A relation card hides its foreign key, and every row has the same value in
// it, so a default on that column would name an order that does nothing. The
// card skips it for the next default column, or newest first.
func TestARelationCardSkipsADefaultOnItsForeignKey(t *testing.T) {
	for name, check := range map[string]struct {
		orders []panel.Order
		rows   []float64
		want   map[string]any
	}{
		"newest first after it": {
			[]panel.Order{panel.Asc("location_id")},
			[]float64{2, 1},
			sortProp("id", "desc", "Newest first", true, "id", "desc"),
		},
		"the next default column": {
			[]panel.Order{panel.Asc("location_id"), panel.Asc("mileage")},
			[]float64{1, 2},
			sortProp("mileage", "asc", "Mileage", true, "mileage", "asc"),
		},
	} {
		t.Run(name, func(t *testing.T) {
			client := clientWithChangedVehicles(t, &sheetRecorder{}, func(vehicles *panel.Resource[models.Vehicle, models.User]) {
				vehicles.OrderBy = check.orders
			})
			admin := fleetUser(t, client.Context(), "admin@fleet.test")

			card := relationOf(t, client.ActingAs(&admin), "/admin/resources/locations/1", "vehicles")

			if ids := rowIDs(card); !slices.Equal(ids, check.rows) {
				t.Fatalf("rows = %v, want %v", ids, check.rows)
			}
			assertSort(t, card["sort"], check.want)
			validatePageProps(t, relationIndexSchema, card)
		})
	}
}

// A morph-many card hides its morph name and filters on its type and id
// columns, so every row has the same type and id and a default on it names an order that does
// nothing. The card skips it for the next default column, or newest first.
func TestAMorphManyCardSkipsADefaultOnItsTypeColumn(t *testing.T) {
	for name, check := range map[string]struct {
		orders []panel.Order
		want   map[string]any
	}{
		"newest first after it": {
			[]panel.Order{panel.Asc("unavailable_type")},
			sortProp("id", "desc", "Newest first", true, "id", "desc"),
		},
		"newest first after its id column": {
			[]panel.Order{panel.Asc("unavailable_id")},
			sortProp("id", "desc", "Newest first", true, "id", "desc"),
		},
		"the next default after type and id": {
			[]panel.Order{panel.Asc("unavailable_type"), panel.Asc("unavailable_id"), panel.Asc("starts_at")},
			sortProp("starts_at", "asc", "Starts", true, "starts_at", "asc"),
		},
		"the next default column": {
			[]panel.Order{panel.Asc("unavailable_type"), panel.Asc("starts_at")},
			sortProp("starts_at", "asc", "Starts", true, "starts_at", "asc"),
		},
	} {
		t.Run(name, func(t *testing.T) {
			client := clientWithPanel(t, func(options *panel.Options) {
				for index, definition := range options.Resources {
					if definition.ResourceKey() != "unavailabilities" {
						continue
					}
					unavailabilities := admin.Unavailabilities
					unavailabilities.OrderBy = check.orders
					options.Resources[index] = unavailabilities
				}
			})
			user := fleetUser(t, client.Context(), "admin@fleet.test")

			card := relationOf(t, client.ActingAs(&user), "/admin/resources/vehicles/4", "unavailabilities")

			if ids := rowIDs(card); !slices.Equal(ids, []float64{1}) {
				t.Fatalf("rows = %v, want [1]", ids)
			}
			assertSort(t, card["sort"], check.want)
			validatePageProps(t, relationIndexSchema, card)
		})
	}
}

// bootFails boots the app without the test client, which would fail the test
// on a boot error, and returns that error. The database is a scratch file.
func bootFails(t *testing.T, options laravel.Options) error {
	t.Helper()
	options.Env = config.ReadTestingEnv(config.Root()).With(map[string]string{
		"APP_ENV":      "testing",
		"APP_KEY":      crypt.GenerateKey(crypt.AES256CBC),
		"DATABASE_URL": "sqlite:" + t.TempDir() + "/boot.sqlite",
	})
	app, err := laravel.New(options)
	if err == nil {
		_ = app.Close()
	}

	return err
}

func TestABadResourceOrderFailsBoot(t *testing.T) {
	options := bootstrap.Options()
	options.Packages = bootstrap.Packages(func(options *panel.Options) {
		changeVehicles(options, func(vehicles *panel.Resource[models.Vehicle, models.User]) {
			vehicles.OrderBy = []panel.Order{panel.Asc("odometer")}
		})
	})

	err := bootFails(t, options)
	if err == nil || !strings.Contains(err.Error(), `panel: "vehicles" orders by "odometer", which isn't a column`) {
		t.Fatalf("boot error = %v, want the order-column error", err)
	}
}

func TestTheListToolAndGlobalSearchFollowTheDefault(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) {
		options.MCP = panel.MCP[models.User]()
		changeVehicles(options, func(vehicles *panel.Resource[models.Vehicle, models.User]) {
			vehicles.OrderBy = []panel.Order{panel.Asc("make")}
		})
	})
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	token := issueToken(t, client, "admin@fleet.test", "0")

	listed := toolSucceeded(t, callTool(t, client, token, "vehicles_search", map[string]any{}))
	ids := []float64{}
	for _, record := range asType[[]any](t, listed[0]["records"], "records") {
		ids = append(ids, asType[float64](t, asType[map[string]any](t, record, "record")["id"], "id"))
	}
	if want := []float64{12, 7, 8, 4, 10, 6, 2, 11, 5, 1, 9, 3}; !slices.Equal(ids, want) {
		t.Errorf("listed ids = %v, want by make, then newest first: %v", ids, want)
	}

	found := groupIDs(searchFor(t, client, &admin, "FLT-000"), "vehicles")
	if want := []int64{7, 8, 4, 6, 2}; !slices.Equal(found, want) {
		t.Errorf("search results = %v, want the first five FLT-000x by make: %v", found, want)
	}
}

type unkeyedLabel struct {
	Label string `db:"label"`
}

func TestAResourceWithoutAnIDColumnFailsBoot(t *testing.T) {
	options := bootstrap.Options()
	options.Packages = bootstrap.Packages(func(options *panel.Options) {
		options.Resources = append(options.Resources, panel.Resource[unkeyedLabel, models.User]{Key: "labels", Name: "Label"})
	})

	err := bootFails(t, options)
	if err == nil || !strings.Contains(err.Error(), `panel: "labels" needs an id column`) {
		t.Fatalf("boot error = %v, want the id-column error", err)
	}
}
