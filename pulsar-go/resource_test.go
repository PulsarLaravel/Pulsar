package panel_test

import (
	"context"
	"strings"
	"testing"

	"panel.local/panel"
)

type gadget struct {
	ID    int64
	VIN   string  `db:"vin"`
	Owner *gadget `model:"belongs_to"`
}

type operator struct{ ID int64 }

func TestUnknownAttributeFailsValidation(t *testing.T) {
	resource := panel.Resource[gadget, operator]{Name: "Car", Fields: []panel.Field{{Attribute: "vinn"}}}

	err := resource.Validate()
	if err == nil || !strings.Contains(err.Error(), `has no column "vinn"`) {
		t.Fatalf("Validate() = %v, want an error saying the resource has no column \"vinn\"", err)
	}
}

func TestDeclaredColumnsValidate(t *testing.T) {
	resource := panel.Resource[gadget, operator]{Name: "Car", Fields: []panel.Field{{Attribute: "vin"}, {Attribute: "id"}}}

	if err := resource.Validate(); err != nil {
		t.Fatalf("Validate() = %v, want nil for real columns", err)
	}
}

func TestRelationshipIsNotAColumn(t *testing.T) {
	resource := panel.Resource[gadget, operator]{Name: "Car", Fields: []panel.Field{{Attribute: "owner"}}}

	if err := resource.Validate(); err == nil {
		t.Fatal("Validate() accepted a relationship field as a column")
	}
}

func TestReadRefusesUnknownAttributes(t *testing.T) {
	resource := panel.Resource[gadget, operator]{Name: "Car", Fields: []panel.Field{{Attribute: "licence_plate"}}}

	values, err := resource.Read(context.Background(), &operator{}, 1)
	if err == nil || !strings.Contains(err.Error(), `has no column "licence_plate"`) {
		t.Fatalf("Read = %v, %v; want the has-no-column error before any lookup", values, err)
	}
}

func TestUpdateRefusesUnknownAttributes(t *testing.T) {
	resource := panel.Resource[gadget, operator]{Name: "Car", Fields: []panel.Field{{Attribute: "licence_plate"}}}

	err := resource.Update(context.Background(), &operator{}, 1, map[string]any{"licence_plate": "X"})
	if err == nil || !strings.Contains(err.Error(), `has no column "licence_plate"`) {
		t.Fatalf("Update = %v; want the has-no-column error before any write", err)
	}
}
