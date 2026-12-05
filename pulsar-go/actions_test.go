package panel_test

import (
	"context"
	"testing"

	"panel.local/panel"
)

func closeTicket(context.Context, *operator, ticket, panel.Input) error {
	return nil
}

func TestActionKeyMustBeURLSafe(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Actions: []panel.Action[ticket, operator]{{Key: "Close It", Label: "Close", Run: closeTicket}}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: action key "Close It" on "tickets" must start with a lowercase letter and use only lowercase letters, digits and dashes` {
		t.Fatalf("Validate() = %v, want the action-key error", err)
	}
}

func TestDuplicateActionKeysFailBoot(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Actions: []panel.Action[ticket, operator]{
		{Key: "close", Label: "Close", Run: closeTicket},
		{Key: "close", Label: "Close again", Run: closeTicket},
	}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: two actions on "tickets" use the key "close"` {
		t.Fatalf("Validate() = %v, want the duplicate-action error", err)
	}
}

func TestActionNeedsRun(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Actions: []panel.Action[ticket, operator]{{Key: "close", Label: "Close"}}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: action "close" on "tickets" has no Run` {
		t.Fatalf("Validate() = %v, want the missing-run error", err)
	}
}

func TestActionFieldsUseFormComponents(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Actions: []panel.Action[ticket, operator]{
		{Key: "close", Label: "Close", Run: closeTicket, Fields: []panel.Field{panel.Badge("Mood", "mood")}},
	}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: action "close" on "tickets" can't ask for "mood": only text, number, select, date and media fields can` {
		t.Fatalf("Validate() = %v, want the component error", err)
	}
}

func TestActionFieldsCantBeNamedIds(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Actions: []panel.Action[ticket, operator]{
		{Key: "close", Label: "Close", Run: closeTicket, Fields: []panel.Field{panel.Text("Ids", "ids")}},
	}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: action "close" on "tickets" can't name a field "ids"` {
		t.Fatalf("Validate() = %v, want the reserved-name error", err)
	}
}

func TestActionMediaFieldsMustBeResourceMediaFields(t *testing.T) {
	photos := panel.Images("Photos", "photos", panel.MediaHooks[ticket]{})
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Actions: []panel.Action[ticket, operator]{
		{Key: "close", Label: "Close", Run: closeTicket, Fields: []panel.Field{photos}},
	}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: action "close" on "tickets" has media field "photos" that isn't a media field of the resource` {
		t.Fatalf("Validate() = %v, want the media-field error", err)
	}
}

func TestBulkActionsCantHaveMediaFields(t *testing.T) {
	photos := panel.Images("Photos", "photos", panel.MediaHooks[ticket]{})
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Fields: []panel.Field{photos}, Actions: []panel.Action[ticket, operator]{
		{Key: "close", Label: "Close", Bulk: true, Run: closeTicket, Fields: []panel.Field{photos}},
	}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: bulk action "close" on "tickets" can't have media field "photos"` {
		t.Fatalf("Validate() = %v, want the bulk media error", err)
	}
}
