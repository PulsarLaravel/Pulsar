package feature_test

import (
	"context"
	"slices"
	"strings"
	"sync"
	"testing"

	"go.laravel.com/laraveltest"
	"panel.local/panel"

	"app/admin"
	"app/models"
)

type labelStore struct {
	mu     sync.Mutex
	labels map[int64][]string
}

func (store *labelStore) load(_ context.Context, company models.Company) ([]string, error) {
	store.mu.Lock()
	defer store.mu.Unlock()

	return store.labels[company.ID], nil
}

func (store *labelStore) save(_ context.Context, company models.Company, names []string) error {
	store.mu.Lock()
	defer store.mu.Unlock()
	store.labels[company.ID] = names

	return nil
}

func (store *labelStore) saved(company int64) []string {
	store.mu.Lock()
	defer store.mu.Unlock()

	return store.labels[company]
}

func knownLabels(context.Context) ([]string, error) {
	return []string{"Airport", "Chauffeur"}, nil
}

func shoutingRenderer(_ context.Context, source string) (string, error) {
	return "<p>" + strings.ToUpper(source) + "</p>", nil
}

func clientWithRichCompanies(t *testing.T, store *labelStore, render func(context.Context, string) (string, error)) *laraveltest.Client {
	t.Helper()

	return clientWithPanel(t, func(options *panel.Options) {
		options.RenderMarkdown = render
		resources := slices.Clone(options.Resources)
		for index, definition := range resources {
			if definition.ResourceKey() != "companies" {
				continue
			}
			companies := admin.Companies
			companies.Fields = append(slices.Clone(companies.Fields),
				panel.Tags[models.Company]("Labels", "labels", knownLabels, store.load, store.save),
				panel.Markdown("Notes", "notes"),
			)
			resources[index] = companies
		}
		options.Resources = resources
	})
}

func companyRecord(t *testing.T, client *laraveltest.Client, user *models.User, path string) (map[string]any, map[string]map[string]any) {
	t.Helper()
	page := visitPanelPage(t, client.ActingAs(user), path)
	descriptors := map[string]map[string]any{}
	for _, field := range page.Props["fields"].([]any) {
		descriptor := field.(map[string]any)
		descriptors[descriptor["attribute"].(string)] = descriptor
	}
	if record, ok := page.Props["record"].(map[string]any); ok {
		return record["values"].(map[string]any), descriptors
	}

	return page.Props["values"].(map[string]any), descriptors
}

func TestTagsAreTrimmedDedupedSavedAndLoaded(t *testing.T) {
	store := &labelStore{labels: map[int64][]string{}}
	client := clientWithRichCompanies(t, store, nil)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"labels": []string{" Airport ", "", "Airport", "Night shift"}}).AssertRedirect("/admin/resources/companies/1")

	values, descriptors := companyRecord(t, client, &admin, "/admin/resources/companies/1")
	if labels := toStrings(values["labels"]); !slices.Equal(labels, []string{"Airport", "Night shift"}) {
		t.Fatalf("labels = %v", labels)
	}
	if descriptors["labels"]["component"] != "tags" {
		t.Fatalf("descriptor = %v", descriptors["labels"])
	}
}

func TestTagsRejectLongNamesAndTooManyTags(t *testing.T) {
	store := &labelStore{labels: map[int64][]string{}}
	client := clientWithRichCompanies(t, store, nil)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	many := make([]string, 21)
	for index := range many {
		many[index] = "label " + itoa(int64(index))
	}

	long := client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"labels": []string{strings.Repeat("x", 51)}}).AssertUnprocessable().Body
	crowded := client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"labels": many}).AssertUnprocessable().Body
	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"labels": "Airport"}).AssertUnprocessable()

	if !strings.Contains(long, "Each tag may not be longer than 50 characters.") {
		t.Fatalf("body = %s", long)
	}
	if !strings.Contains(crowded, "There may not be more than 20 tags.") {
		t.Fatalf("body = %s", crowded)
	}
	if saved := store.saved(1); len(saved) != 0 {
		t.Fatalf("labels were saved: %v", saved)
	}
}

func TestATagsFieldStartsEmptyOnTheCreateForm(t *testing.T) {
	client := clientWithRichCompanies(t, &labelStore{labels: map[int64][]string{}}, nil)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	values, _ := companyRecord(t, client, &admin, "/admin/resources/companies/new")

	if labels, ok := values["labels"].([]any); !ok || len(labels) != 0 {
		t.Fatalf("labels = %#v, want an empty list", values["labels"])
	}
}

func TestMarkdownDetailIsRenderedAndTheFormKeepsTheSource(t *testing.T) {
	client := clientWithRichCompanies(t, &labelStore{labels: map[int64][]string{}}, shoutingRenderer)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"notes": "net 30"}).AssertRedirect("/admin/resources/companies/1")

	detail, descriptors := companyRecord(t, client, &admin, "/admin/resources/companies/1")
	form, _ := companyRecord(t, client, &admin, "/admin/resources/companies/1/edit")

	if detail["notes"] != "<p>NET 30</p>" || descriptors["notes"]["rendered"] != true {
		t.Fatalf("detail notes = %v, descriptor = %v", detail["notes"], descriptors["notes"])
	}
	if form["notes"] != "net 30" {
		t.Fatalf("form notes = %v, want the source", form["notes"])
	}
}

func TestMarkdownWithoutARendererShowsTheSource(t *testing.T) {
	client := clientWithRichCompanies(t, &labelStore{labels: map[int64][]string{}}, nil)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PutJSON("/admin/resources/companies/1", map[string]any{"notes": "## net 30"}).AssertRedirect("/admin/resources/companies/1")

	detail, descriptors := companyRecord(t, client, &admin, "/admin/resources/companies/1")

	if detail["notes"] != "## net 30" || descriptors["notes"]["rendered"] != false {
		t.Fatalf("detail notes = %v, descriptor = %v", detail["notes"], descriptors["notes"])
	}
}
