package panel_test

import (
	"context"
	"reflect"
	"testing"

	"panel.local/panel"
)

func ticketTags(context.Context) ([]panel.Option, error) {
	return []panel.Option{
		{Value: "urgent", Label: "Urgent", Group: "Priority"},
		{Value: "billing", Label: "Billing", Group: "Topic"},
	}, nil
}

func noTags(context.Context, ticket) ([]any, error) {
	return nil, nil
}

func keepTags(context.Context, ticket, []any) error {
	return nil
}

var taggedTickets = panel.Resource[ticket, operator]{
	Key:  "tickets",
	Name: "Ticket",
	Fields: []panel.Field{
		panel.Text("Subject", "subject"),
		panel.Checklist[ticket]("Tags", "tags", ticketTags, noTags, keepTags),
		panel.Computed(panel.Badge("Mood", "mood").Map(map[string]string{"calm": "info"}), func(ticket) any { return "calm" }),
	},
}

func TestChecklistAndComputedFieldsNeedNoColumn(t *testing.T) {
	if err := taggedTickets.Validate(); err != nil {
		t.Fatalf("Validate() = %v", err)
	}
}

func TestChecklistDescriptorCarriesGroupedOptions(t *testing.T) {
	descriptor, err := taggedTickets.Fields[1].Descriptor(context.Background())
	if err != nil {
		t.Fatal(err)
	}

	want := []map[string]any{
		{"value": "urgent", "label": "Urgent", "group": "Priority"},
		{"value": "billing", "label": "Billing", "group": "Topic"},
	}
	if descriptor["component"] != "checklist" || !reflect.DeepEqual(descriptor["options"], want) {
		t.Fatalf("descriptor = %v", descriptor)
	}
	if descriptor["visibility"].(map[string]bool)["index"] {
		t.Fatalf("a checklist is hidden from the index by default, got %v", descriptor["visibility"])
	}
}

func TestComputedFieldIsNeverInForms(t *testing.T) {
	descriptor, err := taggedTickets.Fields[2].Descriptor(context.Background())
	if err != nil {
		t.Fatal(err)
	}

	visibility := descriptor["visibility"].(map[string]bool)
	if visibility["form"] || !visibility["index"] || !visibility["detail"] {
		t.Fatalf("visibility = %v, want index and detail only", visibility)
	}
}

func TestOptionsWithoutAGroupOmitIt(t *testing.T) {
	field := panel.Select("Status", "status", func(context.Context) ([]panel.Option, error) {
		return []panel.Option{{Value: "open", Label: "Open"}}, nil
	})

	descriptor, err := field.Descriptor(context.Background())
	if err != nil {
		t.Fatal(err)
	}
	if _, grouped := descriptor["options"].([]map[string]any)[0]["group"]; grouped {
		t.Fatalf("options = %v, want no group key", descriptor["options"])
	}
}
