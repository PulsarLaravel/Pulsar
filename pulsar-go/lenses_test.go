package panel_test

import (
	"context"
	"strings"
	"testing"

	"go.laravel.com/model"

	"panel.local/panel"
)

func everyTicket(_ context.Context, _ *operator, query *model.Builder[ticket]) (*model.Builder[ticket], error) {
	return query, nil
}

func TestLensKeyMustBeURLSafe(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Lenses: []panel.Lens[ticket, operator]{{Key: "Open Ones", Label: "Open", Query: everyTicket}}}

	if err := resource.Validate(); err == nil || !strings.Contains(err.Error(), `lens key "Open Ones"`) {
		t.Fatalf("Validate() = %v, want an error naming the lens key", err)
	}
}

func TestDuplicateLensKeysFailBoot(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Lenses: []panel.Lens[ticket, operator]{
		{Key: "open", Label: "Open", Query: everyTicket},
		{Key: "open", Label: "Also open", Query: everyTicket},
	}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: two lenses on "tickets" use the key "open"` {
		t.Fatalf("Validate() = %v, want the duplicate-lens error", err)
	}
}

func TestLensFieldsMustBeColumns(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Lenses: []panel.Lens[ticket, operator]{
		{Key: "open", Label: "Open", Query: everyTicket, Fields: []panel.Field{panel.Text("Topic", "topic")}},
	}}

	if err := resource.Validate(); err == nil || !strings.Contains(err.Error(), `has no column "topic"`) {
		t.Fatalf("Validate() = %v, want the unknown-column error", err)
	}
}

func TestLensNeedsAQuery(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Lenses: []panel.Lens[ticket, operator]{{Key: "open", Label: "Open"}}}

	if err := resource.Validate(); err == nil || err.Error() != `panel: lens "open" on "tickets" has no query` {
		t.Fatalf("Validate() = %v, want the missing-query error", err)
	}
}

func TestLensOrderMustBeAColumn(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Lenses: []panel.Lens[ticket, operator]{
		{Key: "open", Label: "Open", Query: everyTicket, OrderBy: []panel.Order{panel.Desc("opened")}},
	}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: lens "open" on "tickets" orders by "opened", which isn't a column` {
		t.Fatalf("Validate() = %v, want the order-column error", err)
	}
}

func TestResourceOrderMustBeAColumn(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", OrderBy: []panel.Order{panel.Asc("subject"), panel.Desc("opened")}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: "tickets" orders by "opened", which isn't a column` {
		t.Fatalf("Validate() = %v, want the order-column error", err)
	}
}

func TestResourceOrderOnColumnsBoots(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", OrderBy: []panel.Order{panel.Asc("opened_on"), panel.Desc("id")}}

	if err := resource.Validate(); err != nil {
		t.Fatalf("Validate() = %v, want nil", err)
	}
}
