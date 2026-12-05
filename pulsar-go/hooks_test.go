package panel_test

import (
	"context"
	"maps"
	"testing"

	"panel.local/panel"
)

func TestColumnValuesReadsDeclaredColumnsOnly(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Fields: []panel.Field{
		panel.Number("ID", "id"),
		panel.Text("Subject", "subject"),
		panel.Computed[ticket](panel.Text("Shout", "shout"), func(record ticket) any { return record.Subject }),
	}}

	values := resource.ColumnValues(ticket{ID: 4, Subject: "Flat tyre", Status: "open"})

	want := map[string]any{"id": int64(4), "subject": "Flat tyre"}
	if !maps.Equal(values, want) {
		t.Fatalf("ColumnValues = %v, want %v", values, want)
	}
}

func TestInPanelIsFalseOutsideARequest(t *testing.T) {
	if panel.InPanel(context.Background()) {
		t.Fatal("InPanel = true outside a panel request")
	}
}

func TestColumnLabelsNameDeclaredColumns(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket", Fields: []panel.Field{
		panel.Text("Subject", "subject"),
		panel.Badge("Status", "status"),
	}}

	labels := resource.ColumnLabels()

	want := map[string]string{"subject": "Subject", "status": "Status"}
	if !maps.Equal(labels, want) {
		t.Fatalf("ColumnLabels = %v, want %v", labels, want)
	}
}

func TestMorphNameIsTheModelsMorphName(t *testing.T) {
	resource := panel.Resource[ticket, operator]{Key: "tickets", Name: "Ticket"}

	if name := resource.MorphName(); name != "ticket" {
		t.Fatalf("MorphName = %q, want ticket", name)
	}
}
