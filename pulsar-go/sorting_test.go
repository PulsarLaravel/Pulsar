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

	tests := []struct {
		name      string
		attribute string
		direction string
		want      any
	}{
		{"ascending", "mileage", "asc", map[string]any{"field": "mileage", "direction": "asc"}},
		{"descending", "make", "desc", map[string]any{"field": "make", "direction": "desc"}},
		{"belongs_to sorts by its foreign key", "location_id", "asc", map[string]any{"field": "location_id", "direction": "asc"}},
		{"undeclared column", "password", "asc", nil},
		{"the id column is not a field", "id", "asc", nil},
		{"hidden from the index", "vin", "asc", nil},
		{"turned off", "notes", "asc", nil},
		{"no column", "reservations", "asc", nil},
		{"translatable", "name", "asc", nil},
		{"missing direction", "mileage", "", nil},
		{"unknown direction", "mileage", "up", nil},
		{"upper-case direction", "mileage", "ASC", nil},
		{"injection through the field", "id;drop table vehicles", "asc", nil},
		{"injection through the direction", "mileage", "asc;--", nil},
		{"empty", "", "", nil},
	}
	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			got := declaredSort(fields, test.attribute, test.direction).prop()
			if !reflect.DeepEqual(got, test.want) {
				t.Fatalf("sort = %#v, want %#v", got, test.want)
			}
		})
	}
}
