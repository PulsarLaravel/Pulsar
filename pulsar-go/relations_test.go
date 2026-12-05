package panel

import (
	"reflect"
	"testing"
)

type garage struct {
	ID   int64
	Name string `db:"name"`
}

type vehicle struct {
	ID       int64
	GarageID int64 `db:"location_id"`
}

type outsider struct{ ID int64 }

func TestUnknownRelatedResourceFailsBoot(t *testing.T) {
	resources := []ResourceDefinition{
		Resource[vehicle, inspector]{Key: "cars", Name: "Car", Fields: []Field{BelongsTo("Location", "location_id", "locaitons")}},
		Resource[garage, inspector]{Key: "locations", Name: "Location"},
	}

	err := validateResources(resources)
	if err == nil || err.Error() != `panel: field "location_id" on "cars" belongs to unknown resource "locaitons"` {
		t.Fatalf("validateResources = %v", err)
	}
}

func TestRelatedResourceWithAnotherUserTypeFailsBoot(t *testing.T) {
	resources := []ResourceDefinition{
		Resource[vehicle, inspector]{Key: "cars", Name: "Car", Fields: []Field{BelongsTo("Location", "location_id", "locations")}},
		Resource[garage, outsider]{Key: "locations", Name: "Location"},
	}

	err := validateResources(resources)
	if err == nil || err.Error() != `panel: field "location_id" on "cars" belongs to "locations", whose user type differs` {
		t.Fatalf("validateResources = %v", err)
	}
}

func TestBelongsToAResourceThatExistsBoots(t *testing.T) {
	resources := []ResourceDefinition{
		Resource[vehicle, inspector]{Key: "cars", Name: "Car", Fields: []Field{BelongsTo("Location", "location_id", "locations")}},
		Resource[garage, inspector]{Key: "locations", Name: "Location"},
	}

	if err := validateResources(resources); err != nil {
		t.Fatalf("validateResources = %v, want nil", err)
	}
}

func TestRelatedValueOutsideScopeHasNoTitleOrLink(t *testing.T) {
	got := relatedValue(1, map[int64]string{}, map[int64]bool{}, "/admin/resources/locations/1")

	want := map[string]any{"id": int64(1), "title": nil, "href": nil}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("relatedValue = %#v, want %#v", got, want)
	}
}

func TestRelatedValueThatCannotBeViewedHasNoLink(t *testing.T) {
	got := relatedValue(1, map[int64]string{1: "Acme O'Hare Garage"}, map[int64]bool{}, "/admin/resources/locations/1")

	want := map[string]any{"id": int64(1), "title": "Acme O'Hare Garage", "href": nil}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("relatedValue = %#v, want %#v", got, want)
	}
}

func TestRelatedValueInScopeLinksToTheRecord(t *testing.T) {
	got := relatedValue(1, map[int64]string{1: "Acme O'Hare Garage"}, map[int64]bool{1: true}, "/admin/resources/locations/1")

	want := map[string]any{"id": int64(1), "title": "Acme O'Hare Garage", "href": "/admin/resources/locations/1"}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("relatedValue = %#v, want %#v", got, want)
	}
}

func TestBelongsToDescriptorNamesItsResource(t *testing.T) {
	descriptor, err := BelongsTo("Location", "location_id", "locations").Descriptor(t.Context())
	if err != nil {
		t.Fatal(err)
	}
	if descriptor["component"] != "belongs_to" || descriptor["resource"] != "locations" {
		t.Fatalf("descriptor = %v", descriptor)
	}
}

func TestHasManyWithoutBackPointingBelongsToFailsBoot(t *testing.T) {
	resources := []ResourceDefinition{
		Resource[vehicle, inspector]{Key: "cars", Name: "Car"},
		Resource[garage, inspector]{Key: "locations", Name: "Location", Fields: []Field{HasMany("Cars", "cars", "cars", "location_id")}},
	}

	err := validateResources(resources)
	if err == nil || err.Error() != `panel: field "cars" on "locations" needs a BelongsTo on "cars"."location_id" pointing back at "locations"` {
		t.Fatalf("validateResources = %v", err)
	}
}

func TestHasManyWithBackPointingBelongsToBoots(t *testing.T) {
	resources := []ResourceDefinition{
		Resource[vehicle, inspector]{Key: "cars", Name: "Car", Fields: []Field{BelongsTo("Location", "location_id", "locations")}},
		Resource[garage, inspector]{Key: "locations", Name: "Location", Fields: []Field{HasMany("Cars", "cars", "cars", "location_id")}},
	}

	if err := validateResources(resources); err != nil {
		t.Fatalf("validateResources = %v, want nil", err)
	}
}

func TestHasManyShowsOnlyOnDetail(t *testing.T) {
	field := HasMany("Cars", "cars", "cars", "location_id")

	if field.visibleIn("index") || field.visibleIn("form") || !field.visibleIn("detail") {
		t.Fatal("a HasMany must show on the detail page only")
	}
}

type absence struct {
	ID              int64
	UnavailableType string `db:"unavailable_type"`
	UnavailableID   int64  `db:"unavailable_id"`
}

func TestMorphTypeOfUnknownResourceFailsBoot(t *testing.T) {
	resources := []ResourceDefinition{
		Resource[vehicle, inspector]{Key: "cars", Name: "Car"},
		Resource[absence, inspector]{Key: "unavailabilities", Name: "Unavailability", Fields: []Field{
			MorphTo("Applies to", "unavailable", MorphType("car", "carz")),
		}},
	}

	err := validateResources(resources)
	if err == nil || err.Error() != `panel: morph type "car" on "unavailabilities" maps to unknown resource "carz"` {
		t.Fatalf("validateResources = %v", err)
	}
}

func TestMorphManyWithoutMatchingMorphToFailsBoot(t *testing.T) {
	resources := []ResourceDefinition{
		Resource[vehicle, inspector]{Key: "cars", Name: "Car", Fields: []Field{
			MorphMany("Unavailabilities", "unavailabilities", "unavailabilities", "unavailable"),
		}},
		Resource[garage, inspector]{Key: "drivers", Name: "Driver"},
		Resource[absence, inspector]{Key: "unavailabilities", Name: "Unavailability", Fields: []Field{
			MorphTo("Applies to", "unavailable", MorphType("driver", "drivers")),
		}},
	}

	err := validateResources(resources)
	if err == nil || err.Error() != `panel: field "unavailabilities" on "cars" needs a MorphTo "unavailable" on "unavailabilities" that lists "cars"` {
		t.Fatalf("validateResources = %v", err)
	}
}

func TestMorphRelationsThatMatchBoot(t *testing.T) {
	resources := []ResourceDefinition{
		Resource[vehicle, inspector]{Key: "cars", Name: "Car", Fields: []Field{
			MorphMany("Unavailabilities", "unavailabilities", "unavailabilities", "unavailable"),
		}},
		Resource[absence, inspector]{Key: "unavailabilities", Name: "Unavailability", Fields: []Field{
			MorphTo("Applies to", "unavailable", MorphType("car", "cars")),
		}},
	}

	if err := validateResources(resources); err != nil {
		t.Fatalf("validateResources = %v, want nil", err)
	}
}

func TestMorphToIsNeverOnAForm(t *testing.T) {
	field := MorphTo("Applies to", "unavailable", MorphType("car", "cars"))

	if field.visibleIn("form") || !field.visibleIn("index") || !field.visibleIn("detail") {
		t.Fatal("a MorphTo shows on index and detail only")
	}
}
