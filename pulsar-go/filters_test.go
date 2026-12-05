package panel_test

import (
	"context"
	"strings"
	"testing"

	"go.laravel.com/model"

	"panel.local/panel"
)

type ticket struct {
	ID       int64
	Status   string `db:"status"`
	Subject  string `db:"subject"`
	OwnerID  int64  `db:"owner_id"`
	OpenedOn string `db:"opened_on"`
}

func noFilter(_ context.Context, _ *operator, query *model.Builder[ticket], _ string) (*model.Builder[ticket], error) {
	return query, nil
}

func ticketStatuses(context.Context) ([]panel.Option, error) {
	return []panel.Option{{Value: "open", Label: "Open"}}, nil
}

func TestFilterableTextFailsBoot(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Fields: []panel.Field{panel.Text("Subject", "subject").Filterable()}}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: field "subject" on "tickets" can't be filtered` {
		t.Fatalf("Validate() = %v, want the can't-be-filtered error", err)
	}
}

func TestFilterableFieldsBoot(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Fields: []panel.Field{
		panel.Select("Status", "status", ticketStatuses).Filterable(),
		panel.Badge("Subject", "subject").Map(map[string]string{"open": "info"}).Filterable(),
		panel.Date("Opened", "opened_on").Filterable(),
	}}

	if err := resource.Validate(); err != nil {
		t.Fatalf("Validate() = %v, want nil", err)
	}
}

func TestDuplicateFilterKeysFailBoot(t *testing.T) {
	resource := panel.Resource[ticket, operator]{
		Key:     "tickets",
		Name:    "Ticket",
		Fields:  []panel.Field{panel.Select("Status", "status", ticketStatuses).Filterable()},
		Filters: []panel.Filter[ticket, operator]{panel.SelectFilter("status", "Status", ticketStatuses, noFilter)},
	}

	err := resource.Validate()
	if err == nil || err.Error() != `panel: two filters on "tickets" use the key "status"` {
		t.Fatalf("Validate() = %v, want the duplicate-key error", err)
	}
}

func TestCustomFilterKeyMustBeSimple(t *testing.T) {
	resource := panel.Resource[ticket, operator]{
		Key:     "tickets",
		Name:    "Ticket",
		Filters: []panel.Filter[ticket, operator]{panel.SelectFilter("Bad Key", "Status", ticketStatuses, noFilter)},
	}

	if err := resource.Validate(); err == nil || !strings.Contains(err.Error(), `"Bad Key"`) {
		t.Fatalf("Validate() = %v, want an error naming the key", err)
	}
}
