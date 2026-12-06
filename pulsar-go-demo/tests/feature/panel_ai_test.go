package feature_test

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"sync"
	"testing"

	"go.laravel.com/db"
	"go.laravel.com/laraveltest"
	"go.laravel.com/webtest"
	"panel.local/panel"

	"app/models"
)

type scriptedTurn struct {
	Deltas     []string          `json:"deltas"`
	Content    []json.RawMessage `json:"content"`
	StopReason string            `json:"stop_reason"`
	Error      bool              `json:"error"`
	Invalid    []string          `json:"invalid"`
}

type scriptedProvider struct {
	mu       sync.Mutex
	script   []scriptedTurn
	requests []panel.AIRequest
}

func (provider *scriptedProvider) Respond(_ context.Context, request panel.AIRequest, text func(string)) (panel.AIResponse, error) {
	provider.mu.Lock()
	provider.requests = append(provider.requests, request)
	if len(provider.script) == 0 {
		provider.mu.Unlock()

		return panel.AIResponse{}, errors.New("the script ran out")
	}
	turn := provider.script[0]
	provider.script = provider.script[1:]
	provider.mu.Unlock()
	if turn.Error {
		return panel.AIResponse{}, errors.New("scripted failure")
	}
	for _, delta := range turn.Deltas {
		text(delta)
	}

	return panel.AIResponse{Content: turn.Content, StopReason: turn.StopReason, Invalid: turn.Invalid}, nil
}

func (provider *scriptedProvider) load(script []scriptedTurn) {
	provider.mu.Lock()
	defer provider.mu.Unlock()
	provider.script = append(provider.script, script...)
}

func (provider *scriptedProvider) lastRequest(t *testing.T) panel.AIRequest {
	t.Helper()
	provider.mu.Lock()
	defer provider.mu.Unlock()
	if len(provider.requests) == 0 {
		t.Fatal("the provider wasn't asked")
	}

	return provider.requests[len(provider.requests)-1]
}

func clientWithAI(t *testing.T, provider panel.AIProvider) *laraveltest.Client {
	t.Helper()

	return clientWithPanel(t, func(options *panel.Options) {
		options.AI = provider
	})
}

type aiFixture struct {
	User  string `json:"user"`
	Turns []struct {
		Send     map[string]any  `json:"send"`
		Decide   string          `json:"decide"`
		Context  string          `json:"context"`
		Provider []scriptedTurn  `json:"provider"`
		Events   json.RawMessage `json:"events"`
	} `json:"turns"`
	Resource   string          `json:"resource"`
	Transcript json.RawMessage `json:"transcript"`
	Messages   json.RawMessage `json:"messages"`
}

type streamEvent struct {
	name string
	data any
}

func readEvents(t *testing.T, body string) []streamEvent {
	t.Helper()
	events := []streamEvent{}
	for chunk := range strings.SplitSeq(strings.TrimSpace(body), "\n\n") {
		name := ""
		data := ""
		for line := range strings.SplitSeq(chunk, "\n") {
			if value, found := strings.CutPrefix(line, "event: "); found {
				name = value
			}
			if value, found := strings.CutPrefix(line, "data: "); found {
				data = value
			}
		}
		if name == "" || data == "" {
			continue
		}
		var decoded any
		if err := json.Unmarshal([]byte(data), &decoded); err != nil {
			t.Fatalf("event %s data %q: %v", name, data, err)
		}
		events = append(events, streamEvent{name: name, data: decoded})
	}

	return events
}

func contains(expected, actual any) bool {
	switch want := expected.(type) {
	case map[string]any:
		got, ok := actual.(map[string]any)
		if !ok {
			return false
		}
		for key, value := range want {
			if !contains(value, got[key]) {
				return false
			}
		}

		return true
	case []any:
		got, ok := actual.([]any)
		if !ok || len(got) != len(want) {
			return false
		}
		for index := range want {
			if !contains(want[index], got[index]) {
				return false
			}
		}

		return true
	}

	return reflect.DeepEqual(normalizeTimestamps(expected), normalizeTimestamps(actual))
}

func decoded(t *testing.T, raw json.RawMessage) any {
	t.Helper()
	var value any
	if err := json.Unmarshal(raw, &value); err != nil {
		t.Fatal(err)
	}

	return value
}

func storedHistory(t *testing.T, client *laraveltest.Client) []any {
	t.Helper()
	rows, err := db.Table("panel_messages").OrderBy("id").Get[struct {
		Role    string `db:"role"`
		Content string `db:"content"`
	}](client.Context())
	if err != nil {
		t.Fatal(err)
	}
	history := []any{}
	for _, row := range rows {
		if row.Role == "display" {
			continue
		}
		var content []any
		if err := json.Unmarshal([]byte(row.Content), &content); err != nil {
			t.Fatal(err)
		}
		for _, block := range content {
			result, ok := block.(map[string]any)
			if !ok || result["type"] != "tool_result" {
				continue
			}
			if text, isText := result["content"].(string); isText && strings.HasPrefix(text, "[") {
				var parsed any
				if json.Unmarshal([]byte(text), &parsed) == nil {
					result["content"] = parsed
				}
			}
		}
		history = append(history, map[string]any{"role": row.Role, "content": content})
	}

	return history
}

func sendTurn(client *laraveltest.Client, user *models.User, conversation any, body map[string]any) *webtest.Response {
	payload := map[string]any{"conversation": conversation, "text": body["text"], "context": body["context"]}

	return client.ActingAs(user).PostJSON("/admin/ai/messages", payload)
}

func conversationOf(t *testing.T, client *laraveltest.Client, user *models.User, resource string) map[string]any {
	t.Helper()
	response := client.ActingAs(user).Get("/admin/ai/conversation?resource=" + resource).AssertOK()
	var answer struct {
		Conversation map[string]any `json:"conversation"`
	}
	if err := json.Unmarshal([]byte(response.Body), &answer); err != nil {
		t.Fatal(err)
	}

	return answer.Conversation
}

func TestAIFixtures(t *testing.T) {
	files, err := filepath.Glob(filepath.Join("..", "..", "..", "conformance", "fixtures", "ai", "*.json"))
	if err != nil || len(files) == 0 {
		t.Fatalf("no fixtures: %v", err)
	}
	for _, file := range files {
		t.Run(strings.TrimSuffix(filepath.Base(file), ".json"), func(t *testing.T) {
			raw, err := os.ReadFile(file)
			if err != nil {
				t.Fatal(err)
			}
			var fixture aiFixture
			if err := json.Unmarshal(raw, &fixture); err != nil {
				t.Fatal(err)
			}
			provider := &scriptedProvider{}
			client := clientWithAI(t, provider)
			user := fleetUser(t, client.Context(), fixture.User)
			var conversation any
			for index, turn := range fixture.Turns {
				provider.load(turn.Provider)
				first := provider.count()
				var response *webtest.Response
				if turn.Decide != "" {
					response = client.ActingAs(&user).PostJSON(fmt.Sprintf("/admin/ai/conversations/%v/confirm", conversation), map[string]any{"decision": turn.Decide})
				} else {
					response = sendTurn(client, &user, conversation, turn.Send)
				}
				response.AssertOK()
				events := readEvents(t, response.Body)
				got := []any{}
				for _, event := range events {
					got = append(got, []any{event.name, event.data})
					if event.name == "conversation" {
						conversation = event.data.(map[string]any)["id"]
					}
				}
				if want := decoded(t, turn.Events); !contains(want, got) {
					pretty, _ := json.MarshalIndent(got, "", "  ")
					t.Fatalf("turn %d events:\n%s", index, pretty)
				}
				if turn.Context != "" {
					if got := provider.contextAt(t, first); got != turn.Context {
						t.Fatalf("turn %d context block = %q\nwant %q", index, got, turn.Context)
					}
				}
			}
			stored := conversationOf(t, client, &user, fixture.Resource)
			if !contains(decoded(t, fixture.Transcript), stored["transcript"]) {
				pretty, _ := json.MarshalIndent(stored["transcript"], "", "  ")
				t.Fatalf("transcript:\n%s", pretty)
			}
			if history := storedHistory(t, client); !contains(decoded(t, fixture.Messages), history) {
				pretty, _ := json.MarshalIndent(history, "", "  ")
				t.Fatalf("stored messages:\n%s", pretty)
			}
		})
	}
}

func (provider *scriptedProvider) count() int {
	provider.mu.Lock()
	defer provider.mu.Unlock()

	return len(provider.requests)
}

func (provider *scriptedProvider) contextAt(t *testing.T, index int) string {
	t.Helper()
	provider.mu.Lock()
	defer provider.mu.Unlock()
	if index >= len(provider.requests) {
		t.Fatalf("no request %d", index)
	}
	messages := provider.requests[index].Messages
	var last struct {
		Content []map[string]any `json:"content"`
	}
	if err := json.Unmarshal(messages[len(messages)-1], &last); err != nil {
		t.Fatal(err)
	}
	found := ""
	for _, block := range last.Content {
		if text, ok := block["text"].(string); ok && strings.HasPrefix(text, "<context>") {
			found = text
		}
	}

	return found
}

func TestAIIsOffWithoutAProvider(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) {
		options.AI = nil
	})
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin")

	if page.Props["panel"].(map[string]any)["ai_url"] != nil {
		t.Fatalf("panel = %v", page.Props["panel"])
	}
	client.ActingAs(&admin).Get("/admin/ai/conversation?resource=vehicles").AssertNotFound()
	client.ActingAs(&admin).PostJSON("/admin/ai/messages", map[string]any{"text": "Hello"}).AssertNotFound()
}

func TestAIURLIsShared(t *testing.T) {
	client := clientWithAI(t, &scriptedProvider{})
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	page := visitPanelPage(t, client.ActingAs(&admin), "/admin")

	if page.Props["panel"].(map[string]any)["ai_url"] != "/admin/ai" {
		t.Fatalf("panel = %v", page.Props["panel"])
	}
	validatePageProps(t, "dashboard", page.Props)
}

func TestAIMessagesAreValidated(t *testing.T) {
	provider := &scriptedProvider{}
	client := clientWithAI(t, provider)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	empty := map[string]any{"resource": "", "record": nil, "search": "", "filters": map[string]any{}}

	blank := sendTurn(client, &admin, nil, map[string]any{"text": " ", "context": empty}).AssertUnprocessable().Body
	long := sendTurn(client, &admin, nil, map[string]any{"text": strings.Repeat("x", 4001), "context": empty}).AssertUnprocessable().Body
	provider.load([]scriptedTurn{{Content: []json.RawMessage{json.RawMessage(`{"type":"tool_use","id":"toolu_1","name":"vehicles_update","input":{"id":1,"mileage":5}}`)}, StopReason: "tool_use"}})
	sendTurn(client, &admin, nil, map[string]any{"text": "Update it", "context": empty}).AssertOK()
	waiting := sendTurn(client, &admin, 1, map[string]any{"text": "And another", "context": empty}).AssertUnprocessable().Body
	nothing := client.ActingAs(&admin).PostJSON("/admin/ai/conversations/1/confirm", map[string]any{"decision": "maybe"}).AssertUnprocessable().Body

	if !strings.Contains(blank, "The text field is required.") || !strings.Contains(long, "The text field must not be greater than 4000 characters.") {
		t.Fatalf("blank %s long %s", blank, long)
	}
	if !strings.Contains(waiting, "Confirm or cancel the waiting action first.") {
		t.Fatalf("waiting = %s", waiting)
	}
	if !strings.Contains(nothing, "The selected decision is invalid.") {
		t.Fatalf("nothing = %s", nothing)
	}
	client.ActingAs(&admin).PostJSON("/admin/ai/conversations/1/confirm", map[string]any{"decision": "cancel"}).AssertOK()
	again := client.ActingAs(&admin).PostJSON("/admin/ai/conversations/1/confirm", map[string]any{"decision": "cancel"}).AssertUnprocessable().Body
	if !strings.Contains(again, "Nothing is waiting for confirmation.") {
		t.Fatalf("again = %s", again)
	}
}

func TestAIConversationsBelongToTheirAdmin(t *testing.T) {
	provider := &scriptedProvider{}
	client := clientWithAI(t, provider)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	empty := map[string]any{"resource": "vehicles", "record": nil, "search": "", "filters": map[string]any{}}
	provider.load([]scriptedTurn{{Content: []json.RawMessage{json.RawMessage(`{"type":"tool_use","id":"toolu_1","name":"vehicles_update","input":{"id":1,"mileage":5}}`)}, StopReason: "tool_use"}})
	sendTurn(client, &admin, nil, map[string]any{"text": "Hello", "context": empty}).AssertOK()

	sendTurn(client, &coordinator, 1, map[string]any{"text": "Hijack", "context": empty}).AssertNotFound()
	client.ActingAs(&coordinator).PostJSON("/admin/ai/conversations/1/confirm", map[string]any{"decision": "confirm"}).AssertNotFound()

	if theirs := conversationOf(t, client, &coordinator, "vehicles"); theirs != nil {
		t.Fatalf("the coordinator sees %v", theirs)
	}
	if mine := conversationOf(t, client, &admin, "vehicles"); mine == nil || mine["pending"] != true {
		t.Fatalf("the admin sees %v", mine)
	}
	if findVehicle(t, client, 1).Mileage == 5 {
		t.Fatal("the coordinator confirmed the admin's action")
	}
}

func TestAIToolsFollowTheAdminsPermissions(t *testing.T) {
	provider := &scriptedProvider{}
	client := clientWithAI(t, provider)
	viewer := fleetUser(t, client.Context(), "robert@acme.test")
	provider.load([]scriptedTurn{{Content: []json.RawMessage{json.RawMessage(`{"type":"text","text":"Hi."}`)}, StopReason: "end_turn"}})

	sendTurn(client, &viewer, nil, map[string]any{"text": "Hello", "context": map[string]any{"resource": "vehicles", "record": nil, "search": "", "filters": map[string]any{}}}).AssertOK()

	request := provider.lastRequest(t)
	names := []string{}
	for _, tool := range request.Tools {
		names = append(names, tool["name"].(string))
	}
	if !slices.Contains(names, "vehicles_search") || slices.Contains(names, "vehicles_create") || slices.Contains(names, "find_available_vehicles") {
		t.Fatalf("tools = %v", names)
	}
	for _, tool := range request.Tools {
		if _, ok := tool["input_schema"].(map[string]any); !ok || tool["description"] == "" {
			t.Fatalf("tool = %v", tool)
		}
	}
	if !strings.Contains(request.System, "Fleet Go") {
		t.Fatalf("system = %q", request.System)
	}
}

func TestAIWritesAreLoggedWithTheConversation(t *testing.T) {
	provider := &scriptedProvider{}
	client := clientWithAI(t, provider)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	context := map[string]any{"resource": "vehicles", "record": 1, "search": "", "filters": map[string]any{}}
	provider.load([]scriptedTurn{
		{Content: []json.RawMessage{json.RawMessage(`{"type":"tool_use","id":"toolu_1","name":"vehicles_update","input":{"id":1,"mileage":9100}}`)}, StopReason: "tool_use"},
		{Content: []json.RawMessage{json.RawMessage(`{"type":"text","text":"Done."}`)}, StopReason: "end_turn"},
	})
	sendTurn(client, &admin, nil, map[string]any{"text": "Update", "context": context}).AssertOK()

	client.ActingAs(&admin).PostJSON("/admin/ai/conversations/1/confirm", map[string]any{"decision": "confirm"}).AssertOK()

	logged := activityLog(t, client)
	last := logged[len(logged)-1]
	if last.Event != "updated" || last.Properties["source"] != "ai" || last.Properties["tool"] != "vehicles_update" || fmt.Sprint(last.Properties["conversation"]) != "1" {
		t.Fatalf("last activity = %+v", last)
	}
	if findVehicle(t, client, 1).Mileage != 9100 {
		t.Fatal("the confirmed update didn't run")
	}
}

func TestAINewConversationsPerResource(t *testing.T) {
	provider := &scriptedProvider{}
	client := clientWithAI(t, provider)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	reply := []scriptedTurn{{Content: []json.RawMessage{json.RawMessage(`{"type":"text","text":"Hi."}`)}, StopReason: "end_turn"}}
	provider.load(reply)
	provider.load(reply)

	sendTurn(client, &admin, nil, map[string]any{"text": "About vehicles", "context": map[string]any{"resource": "vehicles", "record": nil, "search": "", "filters": map[string]any{}}}).AssertOK()
	sendTurn(client, &admin, nil, map[string]any{"text": "About drivers", "context": map[string]any{"resource": "drivers", "record": nil, "search": "", "filters": map[string]any{}}}).AssertOK()

	vehicles := conversationOf(t, client, &admin, "vehicles")
	drivers := conversationOf(t, client, &admin, "drivers")
	if vehicles["title"] != "About vehicles" || drivers["title"] != "About drivers" || vehicles["id"] == drivers["id"] {
		t.Fatalf("vehicles %v drivers %v", vehicles, drivers)
	}
	if conversationOf(t, client, &admin, "locations") != nil {
		t.Fatal("locations should have no conversation")
	}
}
