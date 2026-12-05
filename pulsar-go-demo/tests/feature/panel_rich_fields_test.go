package feature_test

import (
	"slices"
	"strings"
	"testing"

	"go.laravel.com/laraveltest"

	"app/models"
	"app/tests"
)

func recordValues(t *testing.T, client *laraveltest.Client, user *models.User, path string) map[string]any {
	t.Helper()
	values, _ := companyRecord(t, client, user, path)

	return values
}

func sortedRowIDs(t *testing.T, client *laraveltest.Client, path string) []float64 {
	t.Helper()
	ids := rowIDsOf(rowsOf(t, visitPanelPage(t, client, path)))
	slices.Sort(ids)

	return ids
}

func TestCarDetailShowsSeededFeaturesAndRenderedNotes(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	values, descriptors := companyRecord(t, client, &admin, "/admin/resources/cars/1")

	if features := toStrings(values["features"]); !slices.Equal(features, []string{"Wi-Fi", "Privacy glass"}) {
		t.Fatalf("features = %v", features)
	}
	notes, _ := values["notes"].(string)
	if !strings.Contains(notes, `<h2 id="service-history">Service history</h2>`) || !strings.Contains(notes, "<em>replaced</em>") {
		t.Fatalf("notes = %q", notes)
	}
	if descriptors["notes"]["rendered"] != true {
		t.Fatalf("notes descriptor = %v", descriptors["notes"])
	}
}

func TestCarFormKeepsTheNotesSourceAndSuggestsFeatures(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	values, descriptors := companyRecord(t, client, &admin, "/admin/resources/cars/1/edit")

	if notes, _ := values["notes"].(string); !strings.HasPrefix(notes, "## Service history") {
		t.Fatalf("notes = %q, want the source", notes)
	}
	suggested := []string{}
	for _, option := range descriptors["features"]["options"].([]any) {
		suggested = append(suggested, option.(map[string]any)["value"].(string))
	}
	slices.Sort(suggested)
	if !slices.Equal(suggested, []string{"Child seat", "Massage seats", "Privacy glass", "Wi-Fi"}) {
		t.Fatalf("suggestions = %v, want the features vocabulary only", suggested)
	}
}

func TestSavingFeaturesSyncsTheCarsTags(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/cars/1", map[string]any{"features": []string{"Wi-Fi", "Cooler"}}).AssertRedirect("/admin/resources/cars/1")

	if features := toStrings(recordValues(t, client, &admin, "/admin/resources/cars/1")["features"]); !slices.Equal(features, []string{"Wi-Fi", "Cooler"}) {
		t.Fatalf("features = %v", features)
	}
	if features := toStrings(recordValues(t, client, &admin, "/admin/resources/cars/2")["features"]); !slices.Equal(features, []string{"Wi-Fi", "Child seat"}) {
		t.Fatalf("car 2 features = %v, want them untouched", features)
	}
}

func TestAFailedCarUpdateKeepsItsFeatures(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/cars/1", map[string]any{"mileage": "lots", "features": []string{"Cooler"}}).AssertUnprocessable()

	if features := toStrings(recordValues(t, client, &admin, "/admin/resources/cars/1")["features"]); !slices.Equal(features, []string{"Wi-Fi", "Privacy glass"}) {
		t.Fatalf("features = %v, want the seeded ones", features)
	}
}

func TestFilteringCarsByFeatureKeepsTheScope(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	everything := sortedRowIDs(t, client.ActingAs(&admin), "/admin/resources/cars?filter_feature=Wi-Fi")
	acme := sortedRowIDs(t, actingAsFleetUser(t, client, "coordinator@acme.test"), "/admin/resources/cars?filter_feature=Wi-Fi")

	if !slices.Equal(everything, []float64{1, 2, 6}) {
		t.Fatalf("admin rows = %v", everything)
	}
	if !slices.Equal(acme, []float64{1, 2}) {
		t.Fatalf("coordinator rows = %v", acme)
	}
}

func TestDriverDetailShowsLanguages(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	if languages := toStrings(recordValues(t, client, &admin, "/admin/resources/drivers/1")["languages"]); !slices.Equal(languages, []string{"English", "Spanish"}) {
		t.Fatalf("languages = %v", languages)
	}
}

func TestNotesNeverRenderAScript(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/cars/1", map[string]any{"notes": "<script>alert(1)</script>\n\n[x](javascript:alert(1))"}).AssertRedirect("/admin/resources/cars/1")

	notes, _ := recordValues(t, client, &admin, "/admin/resources/cars/1")["notes"].(string)
	if strings.Contains(notes, "<script") || strings.Contains(notes, "javascript:") {
		t.Fatalf("notes = %q", notes)
	}
}
