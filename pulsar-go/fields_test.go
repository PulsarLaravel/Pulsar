package panel

import (
	"context"
	"reflect"
	"strings"
	"testing"

	"go.laravel.com/numeric"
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
				"attribute": "mileage", "label": "Mileage", "component": "number", "required": true, "sortable": true,
				"min": int64(0), "suffix": "mi", "grouped": true,
				"visibility": map[string]bool{"index": true, "detail": true, "form": true},
			},
		},
		{
			name:  "plain number",
			field: Number("Year", "year"),
			want: map[string]any{
				"attribute": "year", "label": "Year", "component": "number", "required": false, "sortable": true,
				"visibility": map[string]bool{"index": true, "detail": true, "form": true},
			},
		},
		{
			name:  "datetime is read-only",
			field: DateTime("Updated", "updated_at"),
			want: map[string]any{
				"attribute": "updated_at", "label": "Updated", "component": "datetime", "required": false, "sortable": true,
				"visibility": map[string]bool{"index": true, "detail": true, "form": false},
			},
		},
		{
			name:  "select lists its options",
			field: Select("Fuel", "fuel_type", noOptions),
			want: map[string]any{
				"attribute": "fuel_type", "label": "Fuel", "component": "select", "required": false, "sortable": true,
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

func TestBadgeDescriptorCarriesItsMap(t *testing.T) {
	descriptor, err := Badge("Status", "status").Map(map[string]string{"out": "info"}).Descriptor(context.Background())
	if err != nil {
		t.Fatal(err)
	}
	if descriptor["component"] != "badge" || !reflect.DeepEqual(descriptor["map"], map[string]string{"out": "info"}) {
		t.Fatalf("descriptor = %v, want a badge mapping out to info", descriptor)
	}
	if descriptor["visibility"].(map[string]bool)["form"] {
		t.Fatal("a badge is display-only, so it must be hidden from forms")
	}
}

func TestColorRejectsAnythingButSixDigitHex(t *testing.T) {
	field := Color("Color", "color")
	for _, input := range []string{"#FFF", "blue", "#12345g"} {
		if _, message := field.normalize(input); message != "The color field must be a hex color like #1e3a8a." {
			t.Fatalf("normalize(%q) message = %q", input, message)
		}
	}
	value, message := field.normalize("#1E3A8A")
	if message != "" || value != "#1e3a8a" {
		t.Fatalf("normalize(#1E3A8A) = %v, %q; want #1e3a8a", value, message)
	}
}

func TestDecimalChecksPlacesAndBounds(t *testing.T) {
	field := Decimal("Rating", "rating").Places(2).MinDecimal("0").MaxDecimal("5")
	cases := map[string]string{
		"4.925": "The rating field may have at most 2 decimal places.",
		"5.01":  "The rating field must not be greater than 5.",
		"-0.10": "The rating field must be at least 0.",
		"4.90":  "",
	}
	for input, want := range cases {
		if _, message := field.normalize(numeric.MustParse(input)); message != want {
			t.Fatalf("normalize(%s) message = %q, want %q", input, message, want)
		}
	}
	if _, err := convert("4,9", reflect.TypeFor[numeric.Decimal]()); err == nil {
		t.Fatal("4,9 converted to a decimal")
	}
	if got := field.typeMessage(describe(reflect.TypeFor[numeric.Decimal]())); got != "The rating field must be a decimal number." {
		t.Fatalf("type message = %q", got)
	}
}

func TestDecimalDescriptorCarriesPlacesAndStringBounds(t *testing.T) {
	descriptor, err := Decimal("Rating", "rating").Places(2).MinDecimal("0").MaxDecimal("5").Descriptor(context.Background())
	if err != nil {
		t.Fatal(err)
	}
	if descriptor["places"] != 2 || descriptor["min"] != "0" || descriptor["max"] != "5" {
		t.Fatalf("descriptor = %v, want places 2, min \"0\", max \"5\"", descriptor)
	}
}

func TestDecimalValuesEncodeAsStrings(t *testing.T) {
	if got := encodeValue(numeric.MustParse("4.90")); got != "4.90" {
		t.Fatalf("encodeValue = %#v, want \"4.90\"", got)
	}
}

func TestTitleDefaultsToNameAndID(t *testing.T) {
	resource := Resource[widget, inspector]{Key: "widgets", Name: "Widget"}
	if got := resource.title(widget{ID: 3}); got != "Widget #3" {
		t.Fatalf("title = %q, want Widget #3", got)
	}
	resource.Title = func(record widget) string { return record.Plate }
	if got := resource.title(widget{ID: 3, Plate: "FLT-0003"}); got != "FLT-0003" {
		t.Fatalf("title = %q, want FLT-0003", got)
	}
}
