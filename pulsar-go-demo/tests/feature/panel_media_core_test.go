package feature_test

import (
	"context"
	"encoding/json"
	"slices"
	"strings"
	"sync"
	"testing"

	"go.laravel.com/laraveltest"
	"go.laravel.com/storage"
	"go.laravel.com/web"
	"go.laravel.com/webtest"
	"panel.local/panel"

	"app/admin"
	"app/models"
	"app/tests"
)

const samplePDF = "%PDF-1.4\n1 0 obj << /Type /Catalog >> endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n"

type storedMedia struct {
	id      int64
	field   string
	name    string
	mime    string
	content []byte
}

type mediaStore struct {
	mu     sync.Mutex
	next   int64
	owners map[int64][]storedMedia
}

func newMediaStore() *mediaStore {
	return &mediaStore{next: 1000, owners: map[int64][]storedMedia{}}
}

func (store *mediaStore) hooks(field string) panel.MediaHooks[models.Company] {
	return panel.MediaHooks[models.Company]{
		Load: func(_ context.Context, company models.Company) ([]panel.MediaItem, error) {
			store.mu.Lock()
			defer store.mu.Unlock()
			items := []panel.MediaItem{}
			for _, media := range store.owners[company.ID] {
				if media.field != field {
					continue
				}
				items = append(items, panel.MediaItem{
					ID:        media.id,
					Name:      media.name,
					Size:      int64(len(media.content)),
					MimeType:  media.mime,
					Thumbnail: strings.HasPrefix(media.mime, "image/"),
				})
			}

			return items, nil
		},
		Sync: func(ctx context.Context, company models.Company, slots []panel.MediaSlot) error {
			store.mu.Lock()
			defer store.mu.Unlock()
			current := store.owners[company.ID]
			next := []storedMedia{}
			for _, media := range current {
				if media.field != field {
					next = append(next, media)
				}
			}
			for _, slot := range slots {
				if slot.Upload == nil {
					for _, media := range current {
						if media.id == slot.ID {
							next = append(next, media)
						}
					}
					continue
				}
				upload := slot.Upload
				content, err := storage.From(ctx).Disk(upload.Disk).Get(ctx, upload.Key)
				if err != nil {
					return err
				}
				store.next++
				next = append(next, storedMedia{id: store.next, field: field, name: upload.Name, mime: upload.MimeType, content: content})
			}
			store.owners[company.ID] = next

			return nil
		},
		Open: func(_ context.Context, company models.Company, id int64, conversion string) (*web.Response, error) {
			store.mu.Lock()
			defer store.mu.Unlock()
			for _, media := range store.owners[company.ID] {
				if media.id == id {
					return web.Text(conversion + ":" + string(media.content)), nil
				}
			}

			return web.Abort(404), nil
		},
	}
}

func (store *mediaStore) count() int {
	store.mu.Lock()
	defer store.mu.Unlock()
	total := 0
	for _, media := range store.owners {
		total += len(media)
	}

	return total
}

func clientWithMediaCompanies(t *testing.T, store *mediaStore) *laraveltest.Client {
	t.Helper()

	return clientWithPanel(t, func(options *panel.Options) {
		resources := slices.Clone(options.Resources)
		for index, definition := range resources {
			if definition.ResourceKey() != "companies" {
				continue
			}
			companies := admin.Companies
			companies.Fields = append(slices.Clone(companies.Fields),
				panel.Image("Emblem", "emblem", store.hooks("emblem")).Accept("image/png", "image/jpeg"),
				panel.Images("Gallery", "gallery", store.hooks("gallery")).Accept("image/png").MaxFiles(2),
				panel.File("Brochure", "brochure", store.hooks("brochure")).Accept("application/pdf").MaxSize(2048),
				panel.File("Dossier", "dossier", store.hooks("dossier")),
			)
			resources[index] = companies
		}
		options.Resources = resources
	})
}

type staged struct {
	Token    string `json:"token"`
	Name     string `json:"name"`
	Size     int64  `json:"size"`
	MimeType string `json:"mime_type"`
}

func stage(t *testing.T, client *laraveltest.Client, user *models.User, field string, file webtest.File) staged {
	t.Helper()
	response := client.ActingAs(user).Upload("/admin/uploads/companies/"+field, nil, file).AssertOK()
	var result staged
	if err := json.Unmarshal([]byte(response.Body), &result); err != nil {
		t.Fatalf("upload answer %s: %v", response.Body, err)
	}

	return result
}

func logoFile() webtest.File {
	return webtest.FakeImage("file", "acme.png", 4, 4)
}

func uploadMessage(t *testing.T, body string) string {
	t.Helper()
	var answer struct {
		Errors map[string]string `json:"errors"`
	}
	if err := json.Unmarshal([]byte(body), &answer); err != nil {
		t.Fatalf("upload answer %s: %v", body, err)
	}

	return answer.Errors["file"]
}

func TestUploadingStagesTheFile(t *testing.T) {
	client := clientWithMediaCompanies(t, newMediaStore())
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	result := stage(t, client, &admin, "emblem", logoFile())

	if len(result.Token) != 64 || result.Name != "acme.png" || result.MimeType != "image/png" || result.Size == 0 {
		t.Fatalf("staged = %+v", result)
	}
	_, descriptors := companyRecord(t, client, &admin, "/admin/resources/companies/1/edit")
	logo := descriptors["emblem"]
	if logo["component"] != "image" || logo["upload_url"] != "/admin/uploads/companies/emblem" || logo["max_size"] != float64(10485760) {
		t.Fatalf("emblem descriptor = %v", logo)
	}
	if accept := toStrings(logo["accept"]); !slices.Equal(accept, []string{"image/png", "image/jpeg"}) {
		t.Fatalf("accept = %v", accept)
	}
	if descriptors["gallery"]["max_files"] != float64(2) {
		t.Fatalf("gallery descriptor = %v", descriptors["gallery"])
	}
}

func TestUploadJudgesTheTypeFromTheBytes(t *testing.T) {
	client := clientWithMediaCompanies(t, newMediaStore())
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	disguised := webtest.File{Field: "file", Name: "brochure.pdf", Content: logoFile().Content}

	body := client.ActingAs(&admin).Upload("/admin/uploads/companies/brochure", nil, disguised).AssertUnprocessable().Body

	if message := uploadMessage(t, body); message != "The file field must be a file of type: pdf." {
		t.Fatalf("message = %q", message)
	}
}

func TestUploadRefusesLargeAndMissingFiles(t *testing.T) {
	client := clientWithMediaCompanies(t, newMediaStore())
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	large := webtest.File{Field: "file", Name: "brochure.pdf", Content: []byte(samplePDF + strings.Repeat(" ", 3000))}

	tooLarge := client.ActingAs(&admin).Upload("/admin/uploads/companies/brochure", nil, large).AssertUnprocessable().Body
	missing := client.ActingAs(&admin).Upload("/admin/uploads/companies/brochure", nil).AssertUnprocessable().Body

	if message := uploadMessage(t, tooLarge); message != "The file field must not be greater than 2 kilobytes." {
		t.Fatalf("too large = %q", message)
	}
	if message := uploadMessage(t, missing); message != "The file field is required." {
		t.Fatalf("missing = %q", message)
	}
}

func TestUploadingToAFieldThatIsntMediaIsForbidden(t *testing.T) {
	client := clientWithMediaCompanies(t, newMediaStore())
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).Upload("/admin/uploads/companies/name", nil, logoFile()).AssertForbidden()
	client.ActingAs(&admin).Upload("/admin/uploads/nowhere/logo", nil, logoFile()).AssertNotFound()
}

func TestAResourceWithoutMediaFieldsForbidsUploads(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).Upload("/admin/uploads/drivers/photo", nil, logoFile()).AssertForbidden()
}

func TestSavingAttachesUploadsAndThePanelServesThem(t *testing.T) {
	store := newMediaStore()
	client := clientWithMediaCompanies(t, store)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	upload := stage(t, client, &admin, "emblem", logoFile())

	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"emblem": []any{map[string]any{"upload": upload.Token}}}).AssertRedirect("/admin/resources/companies/1")

	values, _ := companyRecord(t, client, &admin, "/admin/resources/companies/1")
	logo := values["emblem"].([]any)
	if len(logo) != 1 {
		t.Fatalf("emblem = %v", values["emblem"])
	}
	item := logo[0].(map[string]any)
	if item["id"] != float64(1001) || item["name"] != "acme.png" || item["mime_type"] != "image/png" || item["url"] != "/admin/resources/companies/1/media/1001" || item["thumbnail_url"] != "/admin/resources/companies/1/media/1001/thumb" {
		t.Fatalf("emblem item = %v", item)
	}
	if body := client.ActingAs(&admin).Get("/admin/resources/companies/1/media/1001/thumb").AssertOK().Body; !strings.HasPrefix(body, "thumb:") {
		t.Fatalf("thumbnail body = %q", body)
	}
	if body := client.ActingAs(&admin).Get("/admin/resources/companies/1/media/1001").AssertOK().Body; !strings.HasPrefix(body, ":") {
		t.Fatalf("original body = %q", body)
	}
	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"emblem": []any{map[string]any{"upload": upload.Token}}}).AssertUnprocessable()
}

func TestRemovingAndKeepingMedia(t *testing.T) {
	store := newMediaStore()
	client := clientWithMediaCompanies(t, store)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	first := stage(t, client, &admin, "gallery", webtest.FakeImage("file", "one.png", 2, 2))
	second := stage(t, client, &admin, "gallery", webtest.FakeImage("file", "two.png", 2, 2))
	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"gallery": []any{map[string]any{"upload": first.Token}, map[string]any{"upload": second.Token}}}).AssertRedirect("/admin/resources/companies/1")

	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"gallery": []any{map[string]any{"id": 1002}}}).AssertRedirect("/admin/resources/companies/1")

	values, _ := companyRecord(t, client, &admin, "/admin/resources/companies/1")
	gallery := values["gallery"].([]any)
	if len(gallery) != 1 || gallery[0].(map[string]any)["name"] != "two.png" {
		t.Fatalf("gallery = %v", gallery)
	}
	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"gallery": []any{}}).AssertRedirect("/admin/resources/companies/1")
	if store.count() != 0 {
		t.Fatalf("%d media left", store.count())
	}
}

func TestAFailedSaveAttachesNothingAndTheTokenStillWorks(t *testing.T) {
	store := newMediaStore()
	client := clientWithMediaCompanies(t, store)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	upload := stage(t, client, &admin, "emblem", logoFile())
	logo := []any{map[string]any{"upload": upload.Token}}

	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"name": "", "emblem": logo}).AssertUnprocessable()

	if store.count() != 0 {
		t.Fatalf("a failed save attached %d media", store.count())
	}
	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"emblem": logo}).AssertRedirect("/admin/resources/companies/1")
}

func TestForeignTokensAndIdsAreInvalid(t *testing.T) {
	store := newMediaStore()
	client := clientWithMediaCompanies(t, store)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	theirs := stage(t, client, &coordinator, "emblem", logoFile())
	elsewhere := stage(t, client, &admin, "gallery", webtest.FakeImage("file", "one.png", 2, 2))
	globex := stage(t, client, &admin, "emblem", logoFile())
	client.ActingAs(&admin).PutJSON("/admin/resources/companies/2", map[string]any{"emblem": []any{map[string]any{"upload": globex.Token}}}).AssertRedirect("/admin/resources/companies/2")

	for name, item := range map[string]map[string]any{
		"another user's token":   {"upload": theirs.Token},
		"another field's token":  {"upload": elsewhere.Token},
		"an unknown token":       {"upload": strings.Repeat("ab", 32)},
		"another record's media": {"id": 1001},
		"a malformed item":       {"url": "/x"},
	} {
		body := client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"emblem": []any{item}}).AssertUnprocessable().Body
		if !strings.Contains(body, "The selected emblem is invalid.") {
			t.Fatalf("%s: body = %s", name, body)
		}
	}
	if store.count() != 1 {
		t.Fatalf("media count = %d, want only Globex's emblem", store.count())
	}
}

func TestTooManyMediaItemsAreRefused(t *testing.T) {
	client := clientWithMediaCompanies(t, newMediaStore())
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	first := stage(t, client, &admin, "emblem", logoFile())
	second := stage(t, client, &admin, "emblem", logoFile())

	body := client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"emblem": []any{map[string]any{"upload": first.Token}, map[string]any{"upload": second.Token}}}).AssertUnprocessable().Body

	if !strings.Contains(body, "The emblem field must not have more than 1 items.") {
		t.Fatalf("body = %s", body)
	}
}

func TestServingMediaKeepsToTheRecordAndItsScope(t *testing.T) {
	store := newMediaStore()
	client := clientWithMediaCompanies(t, store)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	upload := stage(t, client, &admin, "emblem", logoFile())
	client.ActingAs(&admin).PutJSON("/admin/resources/companies/2", map[string]any{"emblem": []any{map[string]any{"upload": upload.Token}}}).AssertRedirect("/admin/resources/companies/2")

	client.ActingAs(&coordinator).Get("/admin/resources/companies/2/media/1001").AssertNotFound()
	client.ActingAs(&admin).Get("/admin/resources/companies/1/media/1001").AssertNotFound()
	client.ActingAs(&admin).Get("/admin/resources/companies/2/media/1001/poster").AssertNotFound()
	client.ActingAs(&admin).Get("/admin/resources/companies/2/media/1001").AssertOK()
}

func TestRepeatedMediaItemsAreInvalid(t *testing.T) {
	store := newMediaStore()
	client := clientWithMediaCompanies(t, store)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	first := stage(t, client, &admin, "gallery", webtest.FakeImage("file", "one.png", 2, 2))
	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"gallery": []any{map[string]any{"upload": first.Token}}}).AssertRedirect("/admin/resources/companies/1")
	second := stage(t, client, &admin, "gallery", webtest.FakeImage("file", "two.png", 2, 2))

	for name, items := range map[string][]any{
		"a repeated id":    {map[string]any{"id": 1001}, map[string]any{"id": 1001}},
		"a repeated token": {map[string]any{"upload": second.Token}, map[string]any{"upload": second.Token}},
	} {
		body := client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"gallery": items}).AssertUnprocessable().Body
		if !strings.Contains(body, "The selected gallery is invalid.") {
			t.Fatalf("%s: body = %s", name, body)
		}
	}
	if store.count() != 1 {
		t.Fatalf("media count = %d, want 1", store.count())
	}
}

func TestOnlyImagesAndPDFsAreServedInline(t *testing.T) {
	store := newMediaStore()
	client := clientWithMediaCompanies(t, store)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	page := stage(t, client, &admin, "dossier", webtest.File{Field: "file", Name: "page.html", Content: []byte("<!DOCTYPE html><html><body><script>alert(1)</script></body></html>")})
	emblem := stage(t, client, &admin, "emblem", logoFile())
	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{
		"dossier": []any{map[string]any{"upload": page.Token}},
		"emblem":  []any{map[string]any{"upload": emblem.Token}},
	}).AssertRedirect("/admin/resources/companies/1")

	image := client.ActingAs(&admin).Get("/admin/resources/companies/1/media/1001").AssertOK()
	html := client.ActingAs(&admin).Get("/admin/resources/companies/1/media/1002").AssertOK()

	if !strings.HasPrefix(html.Header.Get("Content-Disposition"), "attachment") {
		t.Fatalf("html disposition = %q", html.Header.Get("Content-Disposition"))
	}
	if strings.HasPrefix(image.Header.Get("Content-Disposition"), "attachment") {
		t.Fatalf("image disposition = %q", image.Header.Get("Content-Disposition"))
	}
	for _, response := range []*webtest.Response{html, image} {
		if response.Header.Get("X-Content-Type-Options") != "nosniff" {
			t.Fatalf("nosniff missing: %v", response.Header)
		}
	}
}
