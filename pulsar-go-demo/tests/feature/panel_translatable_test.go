package feature_test

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"reflect"
	"slices"
	"strings"
	"testing"

	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"go.laravel.com/webtest"

	"panel.local/panel"
	"panel.local/panel/spreadsheet"
	"panel.local/panel/translatable"

	"app/admin"
	"app/models"
	"app/tests"
)

const (
	pickupEnglish = "Meet your driver at door 5E, arrivals level."
	pickupFrench  = "Retrouvez votre chauffeur à la porte 5E, niveau des arrivées."
)

func pickupField() panel.Field {
	return translatable.Markdown[models.Location]("Pickup instructions", "pickup_instructions").Locales("en", "fr").Max(500)
}

func clientWithPickupField(t *testing.T, field panel.Field) *laraveltest.Client {
	t.Helper()
	locations := admin.Locations
	locations.Fields = slices.Clone(admin.Locations.Fields)
	for index, existing := range locations.Fields {
		if existing.Attribute() == "pickup_instructions" {
			locations.Fields[index] = field
		}
	}

	return clientWithLocations(t, locations)
}

func pickupOf(t *testing.T, client *laraveltest.Client, user *models.User, path string) any {
	t.Helper()

	return visitPanelPage(t, client.ActingAs(user), path).Props["record"].(map[string]any)["values"].(map[string]any)["pickup_instructions"]
}

func storedPickup(t *testing.T, client *laraveltest.Client, id int64) map[string]string {
	t.Helper()
	location, err := model.Find[models.Location](client.Context(), id)
	if err != nil {
		t.Fatal(err)
	}

	return location.PickupInstructions.V
}

func TestTheDetailPageShowsEachTranslationRendered(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/locations/1")

	values := page.Props["record"].(map[string]any)["values"].(map[string]any)["pickup_instructions"].(map[string]any)
	if !strings.Contains(values["en"].(string), "<p>"+pickupEnglish+"</p>") || !strings.Contains(values["fr"].(string), "<p>"+pickupFrench+"</p>") {
		t.Fatalf("pickup instructions = %v", values)
	}
	for _, field := range page.Props["fields"].([]any) {
		descriptor := field.(map[string]any)
		if descriptor["attribute"] == "pickup_instructions" && !reflect.DeepEqual(descriptor["locales"], []any{"en", "fr"}) {
			t.Fatalf("descriptor = %v", descriptor)
		}
	}
	if empty := pickupOf(t, client, &admin, "/admin/resources/locations/2"); !reflect.DeepEqual(empty, map[string]any{"en": "", "fr": ""}) {
		t.Fatalf("location 2 = %v", empty)
	}
}

func TestTheFormGetsEachTranslationsSource(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	values := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/locations/1/edit").Props["values"].(map[string]any)

	if !reflect.DeepEqual(values["pickup_instructions"], map[string]any{"en": pickupEnglish, "fr": pickupFrench}) {
		t.Fatalf("form = %v", values["pickup_instructions"])
	}
}

func TestSavingTranslationsDropsEmptyOnesAndNeverRendersScripts(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/locations/2", map[string]any{
		"pickup_instructions": map[string]any{"en": "Door 1 <script>alert(1)</script>", "fr": ""},
	}).AssertRedirect("/admin/resources/locations/2")

	if stored := storedPickup(t, client, 2); !reflect.DeepEqual(stored, map[string]string{"en": "Door 1 <script>alert(1)</script>"}) {
		t.Fatalf("stored = %v", stored)
	}
	shown := pickupOf(t, client, &admin, "/admin/resources/locations/2").(map[string]any)
	if strings.Contains(shown["en"].(string), "<script>") || shown["fr"] != "" {
		t.Fatalf("shown = %v", shown)
	}
}

func TestAnUpdateWithoutTheFieldKeepsItsTranslations(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/locations/1", map[string]any{"phone": "+1 312 555 0199"}).AssertRedirect("/admin/resources/locations/1")

	if stored := storedPickup(t, client, 1); !reflect.DeepEqual(stored, map[string]string{"en": pickupEnglish, "fr": pickupFrench}) {
		t.Fatalf("stored = %v", stored)
	}
}

func TestTranslationsAreValidated(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	cases := []struct {
		value   any
		message string
	}{
		{"Door 5E", "The pickup instructions field must be a set of translations."},
		{map[string]any{"en": 5}, "The pickup instructions field must be a set of translations."},
		{map[string]any{"de": "Tür 5E"}, "The pickup instructions field has no de translation."},
		{map[string]any{"en": "Door", "fr": strings.Repeat("x", 501)}, "The pickup instructions (fr) field must not be longer than 500 characters."},
	}

	for _, each := range cases {
		body := client.ActingAs(&admin).PutJSON("/admin/resources/locations/2", map[string]any{"pickup_instructions": each.value}).AssertUnprocessable().Body
		expectInvalid(t, body, "pickup_instructions", each.message)
	}
	if stored := storedPickup(t, client, 2); len(stored) != 0 {
		t.Fatalf("stored = %v", stored)
	}
}

func TestARequiredTranslationNeedsTheDefaultLanguage(t *testing.T) {
	client := clientWithPickupField(t, pickupField().Required())
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PutJSON("/admin/resources/locations/2", map[string]any{"pickup_instructions": map[string]any{"en": "", "fr": "Porte 2"}}).AssertUnprocessable().Body

	expectInvalid(t, body, "pickup_instructions", "The pickup instructions field is required.")
}

func TestTheListShowsTheTranslationWithFallback(t *testing.T) {
	client := clientWithPickupField(t, translatable.Text[models.Location]("Pickup instructions", "pickup_instructions").Locales("en", "fr"))
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PutJSON("/admin/resources/locations/2", map[string]any{"pickup_instructions": map[string]any{"fr": "Porte 2"}}).AssertRedirect("/admin/resources/locations/2")

	rows := rowsOf(t, visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/locations"))

	shown := map[float64]any{}
	for _, row := range rows {
		shown[row["id"].(float64)] = row["values"].(map[string]any)["pickup_instructions"]
	}
	_, listed := rows[0]["values"].(map[string]any)["pickup_instructions"]
	if !listed || shown[1] != pickupEnglish || shown[2] != "Porte 2" || shown[3] != nil {
		t.Fatalf("list = %v", shown)
	}
}

func TestTranslatableFieldsInToolSchemas(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")

	schema := listedTool(t, client, token, "locations_update")["inputSchema"].(map[string]any)

	pickup := schema["properties"].(map[string]any)["pickup_instructions"].(map[string]any)
	language := map[string]any{"description": "Pickup instructions", "type": "string", "maxLength": float64(500)}
	if pickup["type"] != "object" || pickup["additionalProperties"] != false || !reflect.DeepEqual(pickup["properties"], map[string]any{"en": language, "fr": language}) {
		t.Fatalf("pickup = %v", pickup)
	}
}

func TestExportsWriteTranslationsAsJSON(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	content := client.ActingAs(&admin).Get("/admin/resources/locations/export/csv").AssertOK().Body
	headers, rows, err := spreadsheet.New().Read(context.Background(), "csv", []byte(content))
	if err != nil {
		t.Fatal(err)
	}

	column := slices.Index(headers, "pickup_instructions")
	for _, row := range rows {
		if fmt.Sprint(row[0]) != "1" {
			continue
		}
		var translations map[string]string
		if err := json.Unmarshal([]byte(fmt.Sprint(row[column])), &translations); err != nil || !reflect.DeepEqual(translations, map[string]string{"en": pickupEnglish, "fr": pickupFrench}) {
			t.Fatalf("cell = %v (%v)", row[column], err)
		}
		return
	}
	t.Fatalf("no location 1 in %v", rows)
}

func TestImportsReadTranslationsFromJSON(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	var file bytes.Buffer
	rows := [][]any{{int64(1), ""}, {int64(2), `{"fr": "Porte 2"}`}}
	if err := spreadsheet.New().Write(context.Background(), "csv", &file, []string{"id", "pickup_instructions"}, rows); err != nil {
		t.Fatal(err)
	}

	client.ActingAs(&admin).WithoutRedirects().Upload("/admin/resources/locations/import", nil, webtest.File{Field: "file", Name: "locations.csv", Content: file.Bytes()}).AssertRedirect("/admin/resources/locations")

	if stored := storedPickup(t, client, 2); !reflect.DeepEqual(stored, map[string]string{"fr": "Porte 2"}) {
		t.Fatalf("location 2 = %v", stored)
	}
	if stored := storedPickup(t, client, 1); !reflect.DeepEqual(stored, map[string]string{"en": pickupEnglish, "fr": pickupFrench}) {
		t.Fatalf("location 1 = %v", stored)
	}
}
