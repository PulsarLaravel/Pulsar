package panel_test

import (
	"context"
	"testing"

	"panel.local/panel"
)

func subjectDisplay(context.Context, ticket) (any, error) {
	return nil, nil
}

func TestATranslatableFieldNeedsLocales(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Fields: []panel.Field{panel.Translatable(panel.Text("Subject", "subject"), subjectDisplay)}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: translatable field "subject" on "tickets" has no locales` {
		t.Fatalf("Validate() = %v, want the locales error", err)
	}
}

func TestATranslatableFieldCantBeSearchable(t *testing.T) {
	subject := panel.Translatable(panel.Text("Subject", "subject").Searchable(), subjectDisplay).Locales("en", "fr")
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Fields: []panel.Field{subject}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: translatable field "subject" on "tickets" can't be searchable` {
		t.Fatalf("Validate() = %v, want the searchable error", err)
	}
}
