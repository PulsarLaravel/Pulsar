package feature_test

import (
	"context"
	"fmt"
	"net/url"
	"reflect"
	"slices"
	"testing"

	spatietags "github.com/spatie/laravel-tags-go"
	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"panel.local/panel"

	"app/admin"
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

func TestIndexSortsByAColumnBothWays(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	ascending := sortedVehicles(t, client, "?sort=mileage&direction=asc")
	if ids := rowIDsOf(rowsOf(t, ascending)); !slices.Equal(ids, vehicleIDsByMileage) {
		t.Fatalf("ascending rows = %v, want %v", ids, vehicleIDsByMileage)
	}
	if want := map[string]any{"field": "mileage", "direction": "asc"}; !reflect.DeepEqual(ascending.Props["sort"], want) {
		t.Fatalf("sort = %#v, want %#v", ascending.Props["sort"], want)
	}
	validatePageProps(t, "resource-index", ascending.Props)

	descending := sortedVehicles(t, client, "?sort=mileage&direction=desc")
	if ids := rowIDsOf(rowsOf(t, descending)); !slices.Equal(ids, reversed(vehicleIDsByMileage)) {
		t.Fatalf("descending rows = %v, want %v", ids, reversed(vehicleIDsByMileage))
	}
	if want := map[string]any{"field": "mileage", "direction": "desc"}; !reflect.DeepEqual(descending.Props["sort"], want) {
		t.Fatalf("sort = %#v, want %#v", descending.Props["sort"], want)
	}
}

func TestIndexWithoutASortIsNewestFirstAndSaysSo(t *testing.T) {
	client := tests.New(t).Seed("fleet")

	page := sortedVehicles(t, client, "")

	if sort, present := page.Props["sort"]; !present || sort != nil {
		t.Fatalf("sort = %#v (present %v), want null", sort, present)
	}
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

			if page.Props["sort"] != nil {
				t.Fatalf("sort = %#v, want null", page.Props["sort"])
			}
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

	if page.Props["sort"] != nil {
		t.Fatalf("sort = %#v, want null", page.Props["sort"])
	}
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
	if ids := rowIDsOf(rowsOf(t, own)); !slices.Equal(ids, []float64{10, 2}) || own.Props["sort"] != nil {
		t.Fatalf("rows = %v, sort = %#v; want the lens's mileage order and no sort", ids, own.Props["sort"])
	}

	sorted := visitPanelPage(t, acting, "/admin/resources/vehicles/lenses/high-mileage?sort=mileage&direction=asc")
	if ids := rowIDsOf(rowsOf(t, sorted)); !slices.Equal(ids, []float64{2, 10}) {
		t.Fatalf("rows = %v, want lowest mileage first", ids)
	}
	if want := map[string]any{"field": "mileage", "direction": "asc"}; !reflect.DeepEqual(sorted.Props["sort"], want) {
		t.Fatalf("sort = %#v, want %#v", sorted.Props["sort"], want)
	}
	validatePageProps(t, "lens", sorted.Props)

	offLens := visitPanelPage(t, acting, "/admin/resources/vehicles/lenses/high-mileage?sort=status&direction=asc")
	if ids := rowIDsOf(rowsOf(t, offLens)); !slices.Equal(ids, []float64{10, 2}) || offLens.Props["sort"] != nil {
		t.Fatalf("rows = %v, sort = %#v; a field the lens doesn't show can't sort it", ids, offLens.Props["sort"])
	}
}

func TestRelationCardSortsWithItsOwnParams(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	acting := client.ActingAs(&admin)

	plain := relationOf(t, acting, "/admin/resources/locations/1", "vehicles")
	if ids := rowIDs(plain); !slices.Equal(ids, []float64{2, 1}) || plain["sort"] != nil {
		t.Fatalf("rows = %v, sort = %#v; want newest first and no sort", ids, plain["sort"])
	}

	sorted := relationOf(t, acting, "/admin/resources/locations/1?vehicles_sort=mileage&vehicles_direction=asc", "vehicles")
	if ids := rowIDs(sorted); !slices.Equal(ids, []float64{1, 2}) {
		t.Fatalf("rows = %v, want lowest mileage first", ids)
	}
	if want := map[string]any{"field": "mileage", "direction": "asc"}; !reflect.DeepEqual(sorted["sort"], want) {
		t.Fatalf("sort = %#v, want %#v", sorted["sort"], want)
	}

	for _, query := range []string{"?sort=mileage&direction=asc", "?vehicles_sort=location_id&vehicles_direction=asc", "?vehicles_sort=password&vehicles_direction=asc"} {
		ignored := relationOf(t, acting, "/admin/resources/locations/1"+query, "vehicles")
		if ids := rowIDs(ignored); !slices.Equal(ids, []float64{2, 1}) || ignored["sort"] != nil {
			t.Fatalf("%s: rows = %v, sort = %#v; want the default order", query, ids, ignored["sort"])
		}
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
	if sorted.Props["sort"] != nil {
		t.Fatalf("sort = %#v, want null", sorted.Props["sort"])
	}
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
	if sorted.Props["sort"] != nil {
		t.Fatalf("sort = %#v, want null", sorted.Props["sort"])
	}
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
// mileage order.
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

func TestAChosenSortReplacesTheScopesOrder(t *testing.T) {
	recorder := &sheetRecorder{}
	client := clientWithAnOrderedScope(t, recorder)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	acting := client.ActingAs(&admin)
	byPlate := []float64{1, 2, 4, 5, 6, 7, 8, 10, 11, 12}
	byMileageDesc := []float64{10, 2, 5, 12, 4, 6, 1, 8, 11, 7}

	plain := rowIDsOf(rowsOf(t, sortedVehicles(t, client, "")))
	if !slices.Equal(plain, byPlate) {
		t.Errorf("unsorted rows = %v, want the scope's plate order %v", plain, byPlate)
	}
	sorted := rowIDsOf(rowsOf(t, sortedVehicles(t, client, "?sort=mileage&direction=desc")))
	if !slices.Equal(sorted, byMileageDesc) {
		t.Errorf("sorted rows = %v, want highest mileage first %v", sorted, byMileageDesc)
	}
	if !slices.Equal(slices.Sorted(slices.Values(sorted)), slices.Sorted(slices.Values(plain))) {
		t.Errorf("sorted rows = %v, unsorted = %v; sorting should not change which rows show", sorted, plain)
	}

	lens := "/admin/resources/vehicles/lenses/high-mileage"
	if ids := rowIDsOf(rowsOf(t, visitPanelPage(t, acting, lens))); !slices.Equal(ids, []float64{2, 10}) {
		t.Errorf("lens rows = %v, want the scope's order ahead of the lens's", ids)
	}
	if ids := rowIDsOf(rowsOf(t, visitPanelPage(t, acting, lens+"?sort=mileage&direction=desc"))); !slices.Equal(ids, []float64{10, 2}) {
		t.Errorf("sorted lens rows = %v, want highest mileage first", ids)
	}

	location := "/admin/resources/locations/1"
	if ids := rowIDs(relationOf(t, acting, location, "vehicles")); !slices.Equal(ids, []float64{1, 2}) {
		t.Errorf("relation rows = %v, want the scope's plate order", ids)
	}
	if ids := rowIDs(relationOf(t, acting, location+"?vehicles_sort=mileage&vehicles_direction=desc", "vehicles")); !slices.Equal(ids, []float64{2, 1}) {
		t.Errorf("sorted relation rows = %v, want highest mileage first", ids)
	}

	client.ActingAs(&admin).Get("/admin/resources/vehicles/export/csv").AssertOK()
	if ids := sheetIDs(t, recorder.last(t)); !slices.Equal(ids, []int64{1, 2, 4, 5, 6, 7, 8, 10, 11, 12}) {
		t.Errorf("exported ids = %v, want the scope's plate order", ids)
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
