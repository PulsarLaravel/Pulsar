package feature_test

import (
	"encoding/json"
	"os"
	"strings"
	"testing"

	medialibrary "github.com/spatie/laravel-medialibrary-go"
	"go.laravel.com/laraveltest"
	"go.laravel.com/webtest"

	"app/models"
	"app/tests"
)

func fixture(t *testing.T, name string) []byte {
	t.Helper()
	content, err := os.ReadFile("../../../docs/fleet-media/" + name)
	if err != nil {
		t.Fatal(err)
	}

	return content
}

func stageFor(t *testing.T, client *laraveltest.Client, user *models.User, resource, field string, file webtest.File) string {
	t.Helper()
	response := client.ActingAs(user).Upload("/admin/uploads/"+resource+"/"+field, nil, file).AssertOK()
	var result struct {
		Token string `json:"token"`
	}
	if err := json.Unmarshal([]byte(response.Body), &result); err != nil {
		t.Fatalf("upload answer %s: %v", response.Body, err)
	}

	return result.Token
}

func mediaItems(t *testing.T, client *laraveltest.Client, user *models.User, path, attribute string) []map[string]any {
	t.Helper()
	values, _ := companyRecord(t, client, user, path)
	raw, ok := values[attribute].([]any)
	if !ok {
		t.Fatalf("%s %s = %#v", path, attribute, values[attribute])
	}
	items := make([]map[string]any, 0, len(raw))
	for _, item := range raw {
		items = append(items, item.(map[string]any))
	}

	return items
}

func TestSeededMediaShowsOnDetailPages(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	logo := mediaItems(t, client, &admin, "/admin/resources/companies/1", "logo")
	photos := mediaItems(t, client, &admin, "/admin/resources/vehicles/1", "photos")
	registration := mediaItems(t, client, &admin, "/admin/resources/vehicles/1", "registration")

	if len(logo) != 1 || logo[0]["name"] != "acme-logo.png" || logo[0]["mime_type"] != "image/png" || logo[0]["size"] != float64(len(fixture(t, "acme-logo.png"))) {
		t.Fatalf("logo = %v", logo)
	}
	if len(photos) != 1 || photos[0]["thumbnail_url"] != "/admin/resources/vehicles/1/media/2/thumb" {
		t.Fatalf("photos = %v", photos)
	}
	if len(registration) != 1 || registration[0]["mime_type"] != "application/pdf" || registration[0]["thumbnail_url"] != nil {
		t.Fatalf("registration = %v", registration)
	}
}

func TestThePanelServesOriginalsAndThumbnails(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	original := client.ActingAs(&admin).Get("/admin/resources/vehicles/1/media/3").AssertOK()
	thumbnail := client.ActingAs(&admin).Get("/admin/resources/vehicles/1/media/2/thumb").AssertOK()

	if original.Body != string(fixture(t, "vehicle-1-registration.pdf")) {
		t.Fatalf("registration bytes differ (%d bytes)", len(original.Body))
	}
	if !strings.HasPrefix(thumbnail.Header.Get("Content-Type"), "image/") || len(thumbnail.Body) == 0 {
		t.Fatalf("thumbnail %s, %d bytes", thumbnail.Header.Get("Content-Type"), len(thumbnail.Body))
	}
	client.ActingAs(&admin).Get("/admin/resources/vehicles/1/media/3/thumb").AssertNotFound()
}

func TestUploadingAndSavingVehiclePhotos(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	token := stageFor(t, client, &admin, "vehicles", "photos", webtest.FakeImage("file", "side.png", 32, 20))

	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"photos": []any{map[string]any{"upload": token}, map[string]any{"id": 2}}}).AssertRedirect("/admin/resources/vehicles/1")

	photos := mediaItems(t, client, &admin, "/admin/resources/vehicles/1", "photos")
	if len(photos) != 2 || photos[0]["name"] != "side.png" || photos[1]["name"] != "vehicle-1-front.jpg" {
		t.Fatalf("photos = %v", photos)
	}
	client.ActingAs(&admin).Get(photos[0]["thumbnail_url"].(string)).AssertOK()
}

func TestRemovingTheRegistrationDeletesIt(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"registration": []any{}}).AssertRedirect("/admin/resources/vehicles/1")

	if registration := mediaItems(t, client, &admin, "/admin/resources/vehicles/1", "registration"); len(registration) != 0 {
		t.Fatalf("registration = %v", registration)
	}
	client.ActingAs(&admin).Get("/admin/resources/vehicles/1/media/3").AssertNotFound()
}

func TestARegistrationMustBeAPDFByItsBytes(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	disguised := webtest.File{Field: "file", Name: "registration.pdf", Content: fixture(t, "acme-logo.png")}

	body := client.ActingAs(&admin).Upload("/admin/uploads/vehicles/registration", nil, disguised).AssertUnprocessable().Body

	if !strings.Contains(body, "The file field must be a file of type: pdf.") {
		t.Fatalf("body = %s", body)
	}
}

func TestAnotherUsersTokenAttachesNothing(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	theirs := stageFor(t, client, &coordinator, "vehicles", "photos", webtest.FakeImage("file", "theirs.png", 8, 8))

	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"photos": []any{map[string]any{"upload": theirs}}}).AssertUnprocessable()

	if photos := mediaItems(t, client, &admin, "/admin/resources/vehicles/1", "photos"); len(photos) != 1 {
		t.Fatalf("photos = %v", photos)
	}
}

func TestAFailedVehicleSaveAttachesNothingAndTheTokenStillWorks(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	token := stageFor(t, client, &admin, "vehicles", "photos", webtest.FakeImage("file", "side.png", 8, 8))
	photos := []any{map[string]any{"id": 2}, map[string]any{"upload": token}}

	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"mileage": "lots", "photos": photos}).AssertUnprocessable()
	if saved := mediaItems(t, client, &admin, "/admin/resources/vehicles/1", "photos"); len(saved) != 1 {
		t.Fatalf("a failed save attached photos: %v", saved)
	}

	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/1", map[string]any{"photos": photos}).AssertRedirect("/admin/resources/vehicles/1")
	if saved := mediaItems(t, client, &admin, "/admin/resources/vehicles/1", "photos"); len(saved) != 2 {
		t.Fatalf("photos = %v", saved)
	}
}

func TestMediaOutsideTheScopeIsNotServed(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	token := stageFor(t, client, &admin, "vehicles", "photos", webtest.FakeImage("file", "globex.png", 8, 8))
	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/6", map[string]any{"photos": []any{map[string]any{"upload": token}}}).AssertRedirect("/admin/resources/vehicles/6")

	client.ActingAs(&coordinator).Get("/admin/resources/vehicles/6/media/4").AssertNotFound()
	client.ActingAs(&admin).Get("/admin/resources/vehicles/2/media/2").AssertNotFound()
	client.ActingAs(&coordinator).Get("/admin/resources/vehicles/1/media/2").AssertOK()
}

func TestDeletingACarDropsItsMedia(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	vehicle := newVehicle("VOLVO000000000004", "NEW-0005", acmeLocation)
	vehicle["photos"] = []any{map[string]any{"upload": stageFor(t, client, &admin, "vehicles", "photos", webtest.FakeImage("file", "new.png", 8, 8))}}
	client.ActingAs(&admin).PostJSON("/admin/resources/vehicles", vehicle).AssertRedirect("/admin/resources/vehicles/13")
	if photos := mediaItems(t, client, &admin, "/admin/resources/vehicles/13", "photos"); len(photos) != 1 {
		t.Fatalf("photos = %v", photos)
	}

	client.ActingAs(&admin).Delete("/admin/resources/vehicles/13").AssertRedirect("/admin/resources/vehicles")

	if remaining := countMedia(t, client, "vehicle", "13"); remaining != 0 {
		t.Fatalf("deleted vehicle 13 kept %d media", remaining)
	}
}

func countMedia(t *testing.T, client *laraveltest.Client, ownerType, ownerID string) int {
	t.Helper()
	total := 0
	for _, collection := range []string{"photos", "registration", "logo"} {
		found, err := medialibrary.From(client.Context()).GetMedia(client.Context(), medialibrary.Owner{Type: ownerType, ID: ownerID}, collection)
		if err != nil {
			t.Fatal(err)
		}
		total += len(found)
	}

	return total
}
