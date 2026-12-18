package panel

import (
	"context"
	"reflect"
	"testing"
)

type sortingRecord struct{ ID int64 }

func TestSortableDefaultsByKind(t *testing.T) {
	ctx := context.Background()
	options := func(context.Context) ([]Option, error) { return nil, nil }

	tests := []struct {
		name  string
		field Field
		want  bool
	}{
		{"text", Text("Make", "make"), true},
		{"number", Number("Mileage", "mileage"), true},
		{"decimal", Decimal("Rate", "rate"), true},
		{"date", Date("Due", "due_on"), true},
		{"datetime", DateTime("Updated", "updated_at"), true},
		{"select", Select("Fuel", "fuel_type", options), true},
		{"badge", Badge("Status", "status"), true},
		{"color", Color("Color", "color"), true},
		{"url", URL("Site", "site"), true},
		{"markdown", Markdown("Notes", "notes"), true},
		{"belongs_to", BelongsTo("Location", "location_id", "locations"), true},
		{"has_many", HasMany("Vehicles", "vehicles", "vehicles", "location_id"), false},
		{"morph_many", MorphMany("Notes", "notes", "notes", "notable"), false},
		{"morph_to", MorphTo("Subject", "subject"), false},
		{"computed", Computed(Text("Label", "label"), func(sortingRecord) any { return "" }), false},
		{"computed with context", ComputedContext(Text("Label", "label"), func(context.Context, sortingRecord) (any, error) { return "", nil }), false},
		{"checklist", Checklist("Roles", "roles", options, func(context.Context, sortingRecord) ([]any, error) { return nil, nil }, func(context.Context, sortingRecord, []any) error { return nil }), false},
		{"tags", Tags("Features", "features", func(context.Context) ([]string, error) { return nil, nil }, func(context.Context, sortingRecord) ([]string, error) { return nil, nil }, func(context.Context, sortingRecord, []string) error { return nil }), false},
		{"media", Images("Photos", "photos", MediaHooks[sortingRecord]{}), false},
		{"translatable", Translatable(Text("Name", "name").Locales("en", "fr"), func(context.Context, sortingRecord) (any, error) { return "", nil }), false},
		{"turned off", Text("Make", "make").Sortable(false), false},
		{"turned back on", Text("Make", "make").Sortable(false).Sortable(true), true},
		{"turned on without a column", HasMany("Vehicles", "vehicles", "vehicles", "location_id").Sortable(true), false},
	}
	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			descriptor, err := test.field.Descriptor(ctx)
			if err != nil {
				t.Fatal(err)
			}
			if descriptor["sortable"] != test.want {
				t.Fatalf("sortable = %v, want %v", descriptor["sortable"], test.want)
			}
		})
	}
}

func TestDeclaredSortReadsOnlySortableIndexFields(t *testing.T) {
	fields := []Field{
		Text("Make", "make"),
		Number("Mileage", "mileage"),
		BelongsTo("Location", "location_id", "locations"),
		Text("VIN", "vin").HideFromIndex(),
		Text("Notes", "notes").Sortable(false),
		Translatable(Text("Name", "name").Locales("en", "fr"), func(context.Context, sortingRecord) (any, error) { return "", nil }),
		HasMany("Reservations", "reservations", "reservations", "vehicle_id"),
	}

	newestFirst := map[string]any{"field": "id", "direction": "desc", "label": "Newest first", "default": true, "default_field": "id", "default_direction": "desc"}
	chosen := func(field, direction, label string) map[string]any {
		return map[string]any{"field": field, "direction": direction, "label": label, "default": false, "default_field": "id", "default_direction": "desc"}
	}

	tests := []struct {
		name      string
		attribute string
		direction string
		want      map[string]any
	}{
		{"ascending", "mileage", "asc", chosen("mileage", "asc", "Mileage")},
		{"descending", "make", "desc", chosen("make", "desc", "Make")},
		{"belongs_to sorts by its foreign key", "location_id", "asc", chosen("location_id", "asc", "Location")},
		{"undeclared column", "password", "asc", newestFirst},
		{"the id column is not a field", "id", "asc", newestFirst},
		{"hidden from the index", "vin", "asc", newestFirst},
		{"turned off", "notes", "asc", newestFirst},
		{"no column", "reservations", "asc", newestFirst},
		{"translatable", "name", "asc", newestFirst},
		{"missing direction", "mileage", "", newestFirst},
		{"unknown direction", "mileage", "up", newestFirst},
		{"upper-case direction", "mileage", "ASC", newestFirst},
		{"injection through the field", "id;drop table vehicles", "asc", newestFirst},
		{"injection through the direction", "mileage", "asc;--", newestFirst},
		{"empty", "", "", newestFirst},
	}
	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			got := sortOf(fields, test.attribute, test.direction, nil).prop(fields)
			if !reflect.DeepEqual(got, test.want) {
				t.Fatalf("sort = %#v, want %#v", got, test.want)
			}
		})
	}
}

func TestTheDefaultOrderAndItsTiebreak(t *testing.T) {
	fields := []Field{Number("Mileage", "mileage"), Text("VIN", "vin").HideFromIndex()}

	tests := []struct {
		name      string
		defaults  []Order
		attribute string
		direction string
		want      []Order
	}{
		{"nothing declared", nil, "", "", []Order{Desc("id")}},
		{"a declared column", []Order{Asc("vin")}, "", "", []Order{Asc("vin"), Desc("id")}},
		{"several declared columns", []Order{Desc("mileage"), Asc("vin")}, "", "", []Order{Desc("mileage"), Asc("vin"), Desc("id")}},
		{"oldest first", []Order{Asc("id")}, "", "", []Order{Asc("id")}},
		{"ending in id", []Order{Desc("mileage"), Asc("id")}, "", "", []Order{Desc("mileage"), Asc("id")}},
		{"id ahead of another column", []Order{Desc("id"), Asc("vin")}, "", "", []Order{Desc("id"), Asc("vin")}},
		{"a chosen sort replaces the default", []Order{Asc("vin")}, "mileage", "asc", []Order{Asc("mileage"), Desc("id")}},
		{"a chosen sort replaces oldest first", []Order{Asc("id")}, "mileage", "desc", []Order{Desc("mileage"), Desc("id")}},
	}
	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			if got := sortOf(fields, test.attribute, test.direction, test.defaults).orders(); !reflect.DeepEqual(got, test.want) {
				t.Fatalf("orders = %#v, want %#v", got, test.want)
			}
		})
	}
}

func TestTheSortLabel(t *testing.T) {
	fields := []Field{Number("Mileage", "mileage"), Text("VIN", "vin").HideFromIndex()}

	tests := []struct {
		name     string
		defaults []Order
		want     map[string]any
	}{
		{"newest first", []Order{Desc("id")}, map[string]any{"field": "id", "direction": "desc", "label": "Newest first", "default": true, "default_field": "id", "default_direction": "desc"}},
		{"oldest first", []Order{Asc("id")}, map[string]any{"field": "id", "direction": "asc", "label": "Oldest first", "default": true, "default_field": "id", "default_direction": "asc"}},
		{"a field hidden from the index", []Order{Asc("vin")}, map[string]any{"field": "vin", "direction": "asc", "label": "VIN", "default": true, "default_field": "vin", "default_direction": "asc"}},
		{"a column with no field", []Order{Desc("created_at")}, map[string]any{"field": "created_at", "direction": "desc", "label": "Created at", "default": true, "default_field": "created_at", "default_direction": "desc"}},
		{"only the first column", []Order{Desc("mileage"), Asc("vin")}, map[string]any{"field": "mileage", "direction": "desc", "label": "Mileage", "default": true, "default_field": "mileage", "default_direction": "desc"}},
	}
	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			if got := sortOf(fields, "", "", test.defaults).prop(fields); !reflect.DeepEqual(got, test.want) {
				t.Fatalf("sort = %#v, want %#v", got, test.want)
			}
		})
	}
}

func TestTheSortLabelPrefersTheFirstFieldList(t *testing.T) {
	lensFields := []Field{Number("Odometer", "mileage")}
	resourceFields := []Field{Number("Mileage", "mileage"), Text("VIN", "vin").HideFromIndex()}

	if got := sortOf(lensFields, "", "", []Order{Desc("mileage")}).prop(lensFields, resourceFields)["label"]; got != "Odometer" {
		t.Fatalf("label = %v, want the lens's own label", got)
	}
	if got := sortOf(lensFields, "", "", []Order{Asc("vin")}).prop(lensFields, resourceFields)["label"]; got != "VIN" {
		t.Fatalf("label = %v, want the resource's label for a column the lens doesn't declare", got)
	}
}

func TestTheSortLabelOfAnUndeclaredColumn(t *testing.T) {
	for column, want := range map[string]string{
		"created_at": "Created at",
		"élan_vital": "Élan vital",
		"x":          "X",
		"":           "",
	} {
		if got := sortLabel(Asc(column), nil); got != want {
			t.Errorf("sortLabel(%q) = %q, want %q", column, got, want)
		}
	}
}

func TestTheSortLabelKeepsAFieldsUnicodeLabel(t *testing.T) {
	fields := []Field{Number("Kilométrage", "mileage")}

	if got := sortLabel(Desc("mileage"), [][]Field{fields}); got != "Kilométrage" {
		t.Fatalf("sortLabel = %q, want the label unchanged", got)
	}
}
