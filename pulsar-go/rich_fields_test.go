package panel_test

import (
	"context"
	"reflect"
	"testing"

	"panel.local/panel"
)

func knownLabels(context.Context) ([]string, error) {
	return []string{"Wi-Fi", "Cooler"}, nil
}

func noLabels(context.Context, ticket) ([]string, error) {
	return nil, nil
}

func keepLabels(context.Context, ticket, []string) error {
	return nil
}

var labelledTickets = panel.Resource[ticket, operator]{
	Key:  "tickets",
	Name: "Ticket",
	Fields: []panel.Field{
		panel.Text("Subject", "subject"),
		panel.Tags[ticket]("Labels", "labels", knownLabels, noLabels, keepLabels),
		panel.Markdown("Body", "subject"),
	},
}

func TestTagsFieldNeedsNoColumnAndSuggestsKnownTags(t *testing.T) {
	if err := labelledTickets.Validate(); err != nil {
		t.Fatalf("Validate() = %v", err)
	}
	descriptor, err := labelledTickets.Fields[1].Descriptor(context.Background())
	if err != nil {
		t.Fatal(err)
	}

	want := []map[string]any{{"value": "Wi-Fi", "label": "Wi-Fi"}, {"value": "Cooler", "label": "Cooler"}}
	if descriptor["component"] != "tags" || !reflect.DeepEqual(descriptor["options"], want) {
		t.Fatalf("descriptor = %v", descriptor)
	}
	if descriptor["visibility"].(map[string]bool)["index"] {
		t.Fatalf("tags are hidden from the index, got %v", descriptor["visibility"])
	}
}

func TestMarkdownIsHiddenFromTheIndexAndUnrenderedWithoutARenderer(t *testing.T) {
	descriptor, err := labelledTickets.Fields[2].Descriptor(context.Background())
	if err != nil {
		t.Fatal(err)
	}

	if descriptor["component"] != "markdown" || descriptor["rendered"] != false {
		t.Fatalf("descriptor = %v, want an unrendered markdown field", descriptor)
	}
	if descriptor["visibility"].(map[string]bool)["index"] {
		t.Fatalf("markdown is hidden from the index, got %v", descriptor["visibility"])
	}
}
