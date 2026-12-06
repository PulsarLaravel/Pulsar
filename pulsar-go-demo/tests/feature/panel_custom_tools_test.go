package feature_test

import (
	"reflect"
	"testing"
)

func TestCustomToolIsListedWithItsSchema(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")

	listed := listedTool(t, client, token, "find_available_vehicles")

	want := map[string]any{
		"type":                 "object",
		"additionalProperties": false,
		"required":             []any{"from", "to"},
		"properties": map[string]any{
			"from":        map[string]any{"type": "string", "format": "date", "description": "The first day the vehicle is needed."},
			"to":          map[string]any{"type": "string", "format": "date", "description": "The last day the vehicle is needed."},
			"location_id": map[string]any{"type": "integer", "description": "Only vehicles at this location."},
		},
	}
	if !reflect.DeepEqual(listed["inputSchema"], want) {
		t.Fatalf("schema = %#v", listed["inputSchema"])
	}
	if listed["title"] != "Find available vehicles" || !reflect.DeepEqual(listed["annotations"], map[string]any{"readOnlyHint": true, "destructiveHint": false}) {
		t.Fatalf("tool = %v", listed)
	}
}

func TestCustomToolFindsAvailableVehiclesInScope(t *testing.T) {
	client := clientWithMCP(t)
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	token := issueToken(t, client, "coordinator@acme.test", "1")

	anywhere := toolSucceeded(t, callTool(t, client, token, "find_available_vehicles", map[string]any{"from": "2026-12-07", "to": "2026-12-08"}))
	garage := toolSucceeded(t, callTool(t, client, token, "find_available_vehicles", map[string]any{"from": "2026-12-07", "to": "2026-12-08", "location_id": 1}))

	query := "/admin/resources/vehicles?filter_available_from=2026-12-07&filter_available_to=2026-12-08"
	if anywhere[0]["type"] != "records" || int(anywhere[0]["total"].(float64)) != indexTotal(t, client, &coordinator, query) {
		t.Fatalf("anywhere = %v", anywhere)
	}
	if int(garage[0]["total"].(float64)) != indexTotal(t, client, &coordinator, query+"&filter_location_id=1") {
		t.Fatalf("garage = %v", garage)
	}
}

func TestCustomToolArgumentsAreChecked(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")

	missing := callTool(t, client, token, "find_available_vehicles", map[string]any{"from": "2026-12-07"})
	wrong := callTool(t, client, token, "find_available_vehicles", map[string]any{"from": "soon", "to": "2026-12-08", "location_id": "one"})

	if message, errors := toolError(t, missing); message != "The given data was invalid." || !reflect.DeepEqual(errors, map[string]any{"to": []any{"The to field is required."}}) {
		t.Fatalf("missing = %q %v", message, errors)
	}
	if _, errors := toolError(t, wrong); !reflect.DeepEqual(errors, map[string]any{"from": []any{"The from field is invalid."}, "location_id": []any{"The location_id field is invalid."}}) {
		t.Fatalf("wrong = %v", errors)
	}
}

func TestCustomToolsNeedTheirPermission(t *testing.T) {
	client := clientWithMCP(t)
	viewer := issueToken(t, client, "robert@acme.test", "1")
	manager := issueToken(t, client, "coordinator@acme.test", "1")

	refused := callTool(t, client, viewer, "find_available_vehicles", map[string]any{"from": "2026-12-07", "to": "2026-12-08"})

	if message, _ := toolError(t, refused); message != "This action is unauthorized." {
		t.Fatalf("refused = %q", message)
	}
	for _, name := range toolNames(t, client, viewer) {
		if name == "find_available_vehicles" {
			t.Fatal("the viewer may not use find_available_vehicles")
		}
	}
	found := false
	for _, name := range toolNames(t, client, manager) {
		found = found || name == "find_available_vehicles"
	}
	if !found {
		t.Fatal("the fleet manager should see find_available_vehicles")
	}
}
