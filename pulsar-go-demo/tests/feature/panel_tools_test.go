package feature_test

import (
	"encoding/json"
	"reflect"
	"slices"
	"testing"

	"go.laravel.com/laraveltest"
	"go.laravel.com/model"

	"app/models"
)

type toolOutcome struct {
	blocks  []map[string]any
	failed  bool
	content string
}

func toolNames(t *testing.T, client *laraveltest.Client, token string) []string {
	t.Helper()
	names := []string{}
	for _, listed := range listedTools(t, client, token) {
		names = append(names, listed["name"].(string))
	}

	return names
}

func listedTools(t *testing.T, client *laraveltest.Client, token string) []map[string]any {
	t.Helper()
	answer := rpcAnswer(t, mcpCall(client, token, rpc("tools/list", nil)).AssertOK())
	tools := []map[string]any{}
	for _, each := range answer["result"].(map[string]any)["tools"].([]any) {
		tools = append(tools, each.(map[string]any))
	}

	return tools
}

func listedTool(t *testing.T, client *laraveltest.Client, token, name string) map[string]any {
	t.Helper()
	for _, listed := range listedTools(t, client, token) {
		if listed["name"] == name {
			return listed
		}
	}
	t.Fatalf("%s isn't listed", name)

	return nil
}

func callTool(t *testing.T, client *laraveltest.Client, token, name string, arguments map[string]any) toolOutcome {
	t.Helper()
	answer := rpcAnswer(t, mcpCall(client, token, rpc("tools/call", map[string]any{"name": name, "arguments": arguments})).AssertOK())
	result, ok := answer["result"].(map[string]any)
	if !ok {
		t.Fatalf("%s answered %v", name, answer)
	}
	blocks := []map[string]any{}
	for _, each := range result["structuredContent"].(map[string]any)["blocks"].([]any) {
		blocks = append(blocks, each.(map[string]any))
	}
	content := result["content"].([]any)[0].(map[string]any)["text"].(string)
	var decoded []map[string]any
	if err := json.Unmarshal([]byte(content), &decoded); err != nil || !reflect.DeepEqual(decoded, blocks) {
		t.Fatalf("text content %q doesn't hold the blocks", content)
	}

	return toolOutcome{blocks: blocks, failed: result["isError"] == true, content: content}
}

func toolError(t *testing.T, outcome toolOutcome) (string, map[string]any) {
	t.Helper()
	if !outcome.failed || len(outcome.blocks) != 1 || outcome.blocks[0]["type"] != "error" {
		t.Fatalf("want one error block, got %v (isError %v)", outcome.blocks, outcome.failed)
	}

	return outcome.blocks[0]["message"].(string), outcome.blocks[0]["errors"].(map[string]any)
}

func toolSucceeded(t *testing.T, outcome toolOutcome) []map[string]any {
	t.Helper()
	if outcome.failed {
		t.Fatalf("the tool failed: %v", outcome.blocks)
	}

	return outcome.blocks
}

func outsideVehicle(t *testing.T, client *laraveltest.Client) int64 {
	t.Helper()
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	theirs := rowsOf(t, visitPanelPage(t, client.ActingAs(&coordinator), "/admin/resources/vehicles"))
	for _, row := range rowsOf(t, visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles")) {
		visible := slices.ContainsFunc(theirs, func(their map[string]any) bool { return their["id"] == row["id"] })
		if !visible {
			return int64(row["id"].(float64))
		}
	}
	t.Fatal("every vehicle is in the coordinator's scope")

	return 0
}

func TestToolsListFollowsThePolicies(t *testing.T) {
	client := clientWithMCP(t)
	admin := issueToken(t, client, "admin@fleet.test", "0")
	viewer := issueToken(t, client, "robert@acme.test", "1")

	everything := toolNames(t, client, admin)
	limited := toolNames(t, client, viewer)

	for _, name := range []string{"vehicles_search", "vehicles_get", "vehicles_create", "vehicles_update", "vehicles_delete", "vehicles_take_out_of_rotation", "drivers_create", "reservations_search"} {
		if !slices.Contains(everything, name) {
			t.Fatalf("admin tools %v lack %s", everything, name)
		}
	}
	if !slices.Contains(limited, "vehicles_search") || slices.Contains(limited, "vehicles_create") || slices.Contains(limited, "vehicles_take_out_of_rotation") {
		t.Fatalf("viewer tools = %v", limited)
	}
}

func TestToolSchemasComeFromTheFields(t *testing.T) {
	client := clientWithMCP(t)
	admin := issueToken(t, client, "admin@fleet.test", "0")

	create := listedTool(t, client, admin, "vehicles_create")
	search := listedTool(t, client, admin, "vehicles_search")
	remove := listedTool(t, client, admin, "vehicles_delete")
	action := listedTool(t, client, admin, "vehicles_take_out_of_rotation")

	if create["title"] != "Create a vehicle" || create["description"] != "Create a vehicle. Required: year, make, model, vin, license_plate, location_id, mileage, fuel_type, seats." {
		t.Fatalf("create = %v", create)
	}
	if !reflect.DeepEqual(create["annotations"], map[string]any{"readOnlyHint": false, "destructiveHint": false}) {
		t.Fatalf("annotations = %v", create["annotations"])
	}
	schema := create["inputSchema"].(map[string]any)
	properties := schema["properties"].(map[string]any)
	if schema["type"] != "object" || schema["additionalProperties"] != false {
		t.Fatalf("schema = %v", schema)
	}
	wanted := map[string]any{
		"year":        map[string]any{"type": "integer", "description": "Year", "minimum": float64(1990), "maximum": float64(2100)},
		"vin":         map[string]any{"type": "string", "description": "VIN", "maxLength": float64(17)},
		"location_id": map[string]any{"type": "integer", "description": "The id of a location."},
		"color":       map[string]any{"type": "string", "description": "Color", "pattern": "^#[0-9a-fA-F]{6}$"},
		"features":    map[string]any{"type": "array", "description": "Features", "items": map[string]any{"type": "string"}},
		"notes":       map[string]any{"type": "string", "description": "Notes"},
	}
	for name, want := range wanted {
		if !reflect.DeepEqual(properties[name], want) {
			t.Fatalf("%s = %#v, want %#v", name, properties[name], want)
		}
	}
	fuel := properties["fuel_type"].(map[string]any)
	if fuel["type"] != "string" || len(fuel["enum"].([]any)) == 0 {
		t.Fatalf("fuel_type = %v", fuel)
	}
	for _, missing := range []string{"photos", "registration", "status", "updated_at", "id"} {
		if _, present := properties[missing]; present {
			t.Fatalf("%s shouldn't be in the create schema", missing)
		}
	}
	required := schema["required"].([]any)
	if len(required) != 9 || required[0] != "year" {
		t.Fatalf("required = %v", required)
	}

	filters := search["inputSchema"].(map[string]any)["properties"].(map[string]any)["filters"].(map[string]any)["properties"].(map[string]any)
	for _, name := range []string{"location_id", "fuel_type", "status", "available_from", "available_to", "feature"} {
		if _, present := filters[name]; !present {
			t.Fatalf("search filters %v lack %s", filters, name)
		}
	}
	if !reflect.DeepEqual(remove["annotations"], map[string]any{"readOnlyHint": false, "destructiveHint": true}) || !reflect.DeepEqual(search["annotations"], map[string]any{"readOnlyHint": true, "destructiveHint": false}) {
		t.Fatalf("annotations = %v and %v", remove["annotations"], search["annotations"])
	}
	ids := action["inputSchema"].(map[string]any)["properties"].(map[string]any)["ids"].(map[string]any)
	if action["title"] != "Take out of rotation" || ids["type"] != "array" || ids["minItems"] != float64(1) {
		t.Fatalf("action = %v", action)
	}
}

func TestSearchToolKeepsToTheScopeAndFilters(t *testing.T) {
	client := clientWithMCP(t)
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	token := issueToken(t, client, "coordinator@acme.test", "1")

	all := toolSucceeded(t, callTool(t, client, token, "vehicles_search", map[string]any{}))
	electric := toolSucceeded(t, callTool(t, client, token, "vehicles_search", map[string]any{"search": "o", "filters": map[string]any{"fuel_type": "ev"}}))

	block := all[0]
	want := indexTotal(t, client, &coordinator, "/admin/resources/vehicles")
	if block["type"] != "records" || block["resource"] != "vehicles" || int(block["total"].(float64)) != want || block["per_page"] != float64(25) || block["page"] != float64(1) {
		t.Fatalf("records = %v", block)
	}
	first := block["records"].([]any)[0].(map[string]any)
	if first["title"] == "" || first["values"].(map[string]any)["make"] == nil {
		t.Fatalf("record = %v", first)
	}
	filtered := indexTotal(t, client, &coordinator, "/admin/resources/vehicles?search=o&filter_fuel_type=ev")
	if int(electric[0]["total"].(float64)) != filtered {
		t.Fatalf("filtered total %v, want %d", electric[0]["total"], filtered)
	}
}

func TestGetToolAnswersTheDetailRecordInScope(t *testing.T) {
	client := clientWithMCP(t)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	token := issueToken(t, client, "coordinator@acme.test", "1")
	outside := outsideVehicle(t, client)

	found := toolSucceeded(t, callTool(t, client, token, "vehicles_get", map[string]any{"id": 1}))
	missing := callTool(t, client, token, "vehicles_get", map[string]any{"id": outside})

	detail := visitPanelPage(t, client.ActingAs(&admin), "/admin/resources/vehicles/1").Props["record"].(map[string]any)
	record := found[0]
	if record["type"] != "record" || record["resource"] != "vehicles" || record["id"] != float64(1) || record["title"] != detail["title"] {
		t.Fatalf("record = %v", record)
	}
	if !reflect.DeepEqual(record["values"], detail["values"]) {
		t.Fatalf("values = %v\nwant %v", record["values"], detail["values"])
	}
	if message, errors := toolError(t, missing); message != "No vehicle has the id "+itoa(outside)+"." || len(errors) != 0 {
		t.Fatalf("missing = %q %v", message, errors)
	}
}

func TestCreateToolValidatesAndSaves(t *testing.T) {
	client := clientWithMCP(t)
	admin := issueToken(t, client, "admin@fleet.test", "0")
	viewer := issueToken(t, client, "robert@acme.test", "1")

	invalid := callTool(t, client, admin, "drivers_create", map[string]any{"name": "Sam Reyes"})
	created := toolSucceeded(t, callTool(t, client, admin, "drivers_create", map[string]any{"name": "Sam Reyes", "location_id": 1, "license_number": "IL-D400-9999", "license_expiry": "2030-01-31"}))
	refused := callTool(t, client, viewer, "vehicles_create", map[string]any{"year": 2024})

	message, errors := toolError(t, invalid)
	if message != "The given data was invalid." || !reflect.DeepEqual(errors["license_number"], []any{"The license number field is required."}) {
		t.Fatalf("invalid = %q %v", message, errors)
	}
	driver, err := model.Query[models.Driver]().WhereEq("license_number", "IL-D400-9999").First(client.Context())
	if err != nil {
		t.Fatal(err)
	}
	if created[0]["text"] != "Created driver #"+itoa(driver.ID)+"." || created[1]["type"] != "record" || created[1]["id"] != float64(driver.ID) {
		t.Fatalf("created = %v", created)
	}
	if message, _ := toolError(t, refused); message != "This action is unauthorized." {
		t.Fatalf("refused = %q", message)
	}
}

func TestUpdateToolChangesOnlyTheGivenFieldsInScope(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "coordinator@acme.test", "1")
	outside := outsideVehicle(t, client)
	before := findVehicle(t, client, 1)

	saved := toolSucceeded(t, callTool(t, client, token, "vehicles_update", map[string]any{"id": 1, "mileage": 9100}))
	elsewhere := callTool(t, client, token, "vehicles_update", map[string]any{"id": outside, "mileage": 5})
	noID := callTool(t, client, token, "vehicles_update", map[string]any{"mileage": 5})
	textID := callTool(t, client, token, "vehicles_update", map[string]any{"id": "abc"})
	wrong := callTool(t, client, token, "vehicles_update", map[string]any{"id": 1, "mileage": "lots", "colour": "red"})

	after := findVehicle(t, client, 1)
	if saved[0]["text"] != "Saved vehicle #1." || after.Mileage != 9100 || after.Make != before.Make {
		t.Fatalf("saved = %v, vehicle %+v", saved, after)
	}
	if message, _ := toolError(t, elsewhere); message != "No vehicle has the id "+itoa(outside)+"." {
		t.Fatalf("elsewhere = %q", message)
	}
	if _, errors := toolError(t, noID); !reflect.DeepEqual(errors["id"], []any{"The id field is required."}) {
		t.Fatalf("no id = %v", errors)
	}
	if _, errors := toolError(t, textID); !reflect.DeepEqual(errors["id"], []any{"The id field must be a whole number."}) {
		t.Fatalf("text id = %v", errors)
	}
	_, errors := toolError(t, wrong)
	if !reflect.DeepEqual(errors["mileage"], []any{"The mileage field must be a whole number."}) || !reflect.DeepEqual(errors["colour"], []any{`Vehicle has no editable field "colour".`}) {
		t.Fatalf("wrong = %v", errors)
	}
	if findVehicle(t, client, 1).Mileage != 9100 {
		t.Fatal("an invalid update saved")
	}
}

func TestDeleteToolRemovesTheRecord(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")
	created := toolSucceeded(t, callTool(t, client, token, "drivers_create", map[string]any{"name": "Sam Reyes", "location_id": 1, "license_number": "IL-D400-9999", "license_expiry": "2030-01-31"}))
	id := int64(created[1]["id"].(float64))

	removed := toolSucceeded(t, callTool(t, client, token, "drivers_delete", map[string]any{"id": id}))
	again := callTool(t, client, token, "drivers_get", map[string]any{"id": id})

	if removed[0]["text"] != "Deleted driver #"+itoa(id)+"." || len(removed) != 1 {
		t.Fatalf("removed = %v", removed)
	}
	if message, _ := toolError(t, again); message != "No driver has the id "+itoa(id)+"." {
		t.Fatalf("again = %q", message)
	}
}

func TestActionToolRunsTheAction(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")

	ran := toolSucceeded(t, callTool(t, client, token, "vehicles_take_out_of_rotation", map[string]any{"ids": []int{3}, "from": "2027-02-01", "until": "2027-02-03", "reason": "cleaning"}))
	empty := callTool(t, client, token, "vehicles_take_out_of_rotation", map[string]any{"ids": []int{}, "from": "2027-02-01", "until": "2027-02-03", "reason": "cleaning"})

	if ran[0]["type"] != "text" || ran[0]["text"] == "" {
		t.Fatalf("ran = %v", ran)
	}
	if message, errors := toolError(t, empty); message != "The given data was invalid." || errors["ids"] == nil {
		t.Fatalf("empty = %q %v", message, errors)
	}
}

func TestActionRunsThroughAToolAreLoggedAsMCP(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")

	toolSucceeded(t, callTool(t, client, token, "vehicles_take_out_of_rotation", map[string]any{"ids": []int{3}, "from": "2027-02-01", "until": "2027-02-03", "reason": "cleaning"}))

	for _, entry := range activityLog(t, client) {
		if entry.Event != "run" {
			continue
		}
		if entry.Properties["source"] != "mcp" || entry.Properties["tool"] != "vehicles_take_out_of_rotation" {
			t.Fatalf("run activity = %+v", entry)
		}
		return
	}
	t.Fatal("no run activity")
}

func TestToolWritesAreLoggedAsMCP(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")

	toolSucceeded(t, callTool(t, client, token, "vehicles_update", map[string]any{"id": 1, "mileage": 9100}))

	logged := activityLog(t, client)
	last := logged[len(logged)-1]
	if last.Event != "updated" || last.Properties["source"] != "mcp" || last.Properties["tool"] != "vehicles_update" {
		t.Fatalf("last activity = %+v", last)
	}
}
