package feature_test

import (
	"bytes"
	"encoding/json"
	"strings"
	"testing"

	medialibrary "github.com/spatie/laravel-medialibrary-go"
	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"go.laravel.com/webtest"

	"app/models"
	"app/tests"
)

const (
	checkInUploads = "/admin/uploads/reservations/actions/check-in/damage_photos"
	checkIn        = "/admin/resources/reservations/actions/check-in"
)

func stageForAction(t *testing.T, client *laraveltest.Client, user *models.User, name string) string {
	t.Helper()
	response := client.ActingAs(user).Upload(checkInUploads, nil, webtest.FakeImage("file", name, 8, 8)).AssertOK()
	var result struct {
		Token string `json:"token"`
	}
	if err := json.Unmarshal([]byte(response.Body), &result); err != nil {
		t.Fatalf("upload answer %s: %v", response.Body, err)
	}

	return result.Token
}

func damagePhotos(t *testing.T, client *laraveltest.Client, user *models.User, id string) []string {
	t.Helper()
	values := visitPanelPage(t, client.ActingAs(user), "/admin/resources/reservations/"+id).Props["record"].(map[string]any)["values"].(map[string]any)
	names := []string{}
	for _, item := range values["damage_photos"].([]any) {
		names = append(names, item.(map[string]any)["name"].(string))
	}

	return names
}

func TestCheckingInWithDamagePhotosAttachesThem(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	token := stageForAction(t, client, &admin, "scratch.png")

	toast := toastAfter(t, client.ActingAs(&admin), "/admin/resources/reservations/9", checkIn, map[string]any{
		"ids": []int64{9}, "odometer": 21500, "fuel": 80, "damage_photos": []any{map[string]any{"upload": token}},
	})

	if toast != "Check in: done." {
		t.Fatalf("toast = %q", toast)
	}
	if names := damagePhotos(t, client, &admin, "9"); len(names) != 1 || names[0] != "scratch.png" {
		t.Fatalf("damage photos = %v", names)
	}
}

func TestCheckInAppendsToExistingDamagePhotos(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	ctx := client.Context()
	admin := fleetUser(t, ctx, "admin@fleet.test")
	reservation, err := model.Find[models.Reservation](ctx, 9)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := medialibrary.AddMediaFromStream(ctx, &reservation, "before.jpg", bytes.NewReader(fixture(t, "vehicle-1-front.jpg"))).ToMediaCollection(ctx, "damage_photos"); err != nil {
		t.Fatal(err)
	}
	token := stageForAction(t, client, &admin, "after.png")

	client.ActingAs(&admin).PostJSON(checkIn, map[string]any{
		"ids": []int64{9}, "odometer": 21500, "fuel": 80, "damage_photos": []any{map[string]any{"upload": token}},
	})

	if names := damagePhotos(t, client, &admin, "9"); strings.Join(names, ",") != "before.jpg,after.png" {
		t.Fatalf("damage photos = %v", names)
	}
}

func TestAFailedCheckInAttachesNothingAndTheTokenStillWorks(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	token := stageForAction(t, client, &admin, "dent.png")
	photos := []any{map[string]any{"upload": token}}

	body := client.ActingAs(&admin).PostJSON(checkIn, map[string]any{"ids": []int64{9}, "odometer": 100, "fuel": 80, "damage_photos": photos}).AssertUnprocessable().Body
	if !strings.Contains(body, "odometer") {
		t.Fatalf("body = %s", body)
	}
	if names := damagePhotos(t, client, &admin, "9"); len(names) != 0 {
		t.Fatalf("a failed check-in attached %v", names)
	}

	client.ActingAs(&admin).PostJSON(checkIn, map[string]any{"ids": []int64{9}, "odometer": 21500, "fuel": 80, "damage_photos": photos})
	if names := damagePhotos(t, client, &admin, "9"); len(names) != 1 {
		t.Fatalf("damage photos = %v", names)
	}
}

func TestActionMediaAcceptsOnlyUploads(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PostJSON(checkIn, map[string]any{
		"ids": []int64{9}, "odometer": 21500, "fuel": 80, "damage_photos": []any{map[string]any{"id": 1}},
	}).AssertUnprocessable().Body

	expectInvalid(t, body, "damage_photos", "The selected damage photos is invalid.")
}

func TestActionUploadsFollowTheActionGateAndTheField(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	viewer := fleetUser(t, client.Context(), "robert@acme.test")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	image := webtest.FakeImage("file", "x.png", 8, 8)

	client.ActingAs(&viewer).Upload(checkInUploads, nil, image).AssertForbidden()
	client.ActingAs(&admin).Upload("/admin/uploads/reservations/actions/check-in/notes", nil, image).AssertForbidden()
	client.ActingAs(&admin).Upload("/admin/uploads/reservations/actions/check-out/damage_photos", nil, image).AssertForbidden()
	disguised := webtest.File{Field: "file", Name: "photo.png", Content: fixture(t, "vehicle-1-registration.pdf")}
	body := client.ActingAs(&admin).Upload(checkInUploads, nil, disguised).AssertUnprocessable().Body
	if !strings.Contains(body, "The file field must be a file of type: jpg, png.") {
		t.Fatalf("body = %s", body)
	}
}

func TestTheCheckInDescriptorCarriesItsUploadURL(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/reservations/9")

	for _, action := range page.Props["actions"].([]any) {
		described := action.(map[string]any)
		if described["key"] != "check-in" {
			continue
		}
		fields := described["fields"].([]any)
		photos := fields[len(fields)-1].(map[string]any)
		if photos["attribute"] != "damage_photos" || photos["upload_url"] != checkInUploads || photos["component"] != "images" {
			t.Fatalf("damage photos = %v", photos)
		}
		return
	}
	t.Fatal("no check-in action")
}

func TestPreferencesSaveAndRender(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/users/3", map[string]any{"preferences": "**Window seat**"}).AssertRedirect("/admin/resources/users/3")
	values := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/users/3").Props["record"].(map[string]any)["values"].(map[string]any)

	if !strings.Contains(values["preferences"].(string), "<strong>Window seat</strong>") {
		t.Fatalf("preferences = %v", values["preferences"])
	}
}
