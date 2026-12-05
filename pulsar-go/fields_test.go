package panel

import (
	"context"
	"reflect"
	"strings"
	"testing"
)

type widget struct {
	ID    int64
	Plate string `db:"license_plate"`
}

type inspector struct{ ID int64 }

func TestRegisterRejectsMisspelledField(t *testing.T) {
	resources := []ResourceDefinition{
		Resource[widget, inspector]{Key: "widgets", Name: "Widget", Fields: []Field{Text("Plate", "licence_plate")}},
	}

	err := validateResources(resources)
	if err == nil || !strings.Contains(err.Error(), `has no column "licence_plate"`) {
		t.Fatalf("validateResources = %v, want the misspelled column reported", err)
	}
}

func TestRegisterRejectsDuplicateKeys(t *testing.T) {
	resources := []ResourceDefinition{
		Resource[widget, inspector]{Key: "widgets", Name: "Widget", Fields: []Field{Text("Plate", "license_plate")}},
		Resource[widget, inspector]{Key: "widgets", Name: "Widget", Fields: []Field{Text("Plate", "license_plate")}},
	}

	err := validateResources(resources)
	if err == nil || !strings.Contains(err.Error(), `"widgets"`) {
		t.Fatalf("validateResources = %v, want a duplicate-key error", err)
	}
}

func TestDescriptorShapes(t *testing.T) {
	ctx := context.Background()
	noOptions := func(context.Context) ([]Option, error) { return []Option{{Value: "ev", Label: "EV"}}, nil }

	tests := []struct {
		name  string
		field Field
		want  map[string]any
	}{
		{
			name:  "grouped number with a suffix",
			field: Number("Mileage", "mileage").Required().Min(0).Suffix("mi").Grouped(),
			want: map[string]any{
				"attribute": "mileage", "label": "Mileage", "component": "number", "required": true,
				"min": int64(0), "suffix": "mi", "grouped": true,
				"visibility": map[string]bool{"index": true, "detail": true, "form": true},
			},
		},
		{
			name:  "plain number",
			field: Number("Year", "year"),
			want: map[string]any{
				"attribute": "year", "label": "Year", "component": "number", "required": false,
				"visibility": map[string]bool{"index": true, "detail": true, "form": true},
			},
		},
		{
			name:  "datetime is read-only",
			field: DateTime("Updated", "updated_at"),
			want: map[string]any{
				"attribute": "updated_at", "label": "Updated", "component": "datetime", "required": false,
				"visibility": map[string]bool{"index": true, "detail": true, "form": false},
			},
		},
		{
			name:  "select lists its options",
			field: Select("Fuel", "fuel_type", noOptions),
			want: map[string]any{
				"attribute": "fuel_type", "label": "Fuel", "component": "select", "required": false,
				"options":    []map[string]any{{"value": "ev", "label": "EV"}},
				"visibility": map[string]bool{"index": true, "detail": true, "form": true},
			},
		},
	}
	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			got, err := test.field.Descriptor(ctx)
			if err != nil {
				t.Fatal(err)
			}
			if !reflect.DeepEqual(got, test.want) {
				t.Fatalf("Descriptor = %#v, want %#v", got, test.want)
			}
		})
	}
}

func TestMessageOverridesFillPlaceholders(t *testing.T) {
	field := Text("Make", "make").Max(5).Messages(map[string]string{"max": "Keep :attribute to :max characters."})

	if got := field.boundsMessage("toolong"); got != "Keep make to 5 characters." {
		t.Fatalf("boundsMessage = %q", got)
	}
	if got := field.boundsMessage("short"); got != "" {
		t.Fatalf("boundsMessage for an allowed value = %q, want empty", got)
	}
}

func TestDefaultMessagesWithoutOverrides(t *testing.T) {
	field := Number("Seats", "seats").Min(1)

	if got := field.boundsMessage(int64(0)); got != "The seats field must be at least 1." {
		t.Fatalf("boundsMessage = %q", got)
	}
}

func TestDateFieldDescriptorIsADate(t *testing.T) {
	descriptor, err := Date("License expiry", "license_expiry").Descriptor(context.Background())
	if err != nil {
		t.Fatal(err)
	}
	if descriptor["component"] != "date" {
		t.Fatalf("component = %v, want date", descriptor["component"])
	}
}
