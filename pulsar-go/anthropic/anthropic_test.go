package anthropic_test

import (
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"panel.local/panel"
	"panel.local/panel/anthropic"
)

const recorded = `event: message_start
data: {"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","model":"claude-opus-5-5","content":[],"stop_reason":null,"usage":{"input_tokens":10,"output_tokens":1}}}

event: content_block_start
data: {"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}

event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig-abc"}}

event: content_block_stop
data: {"type":"content_block_stop","index":0}

event: content_block_start
data: {"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}

event: content_block_delta
data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Let me "}}

event: content_block_delta
data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"look."}}

event: content_block_stop
data: {"type":"content_block_stop","index":1}

event: content_block_start
data: {"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"toolu_1","name":"cars_search","input":{}}}

event: content_block_delta
data: {"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{\"filters\": {\"fuel_"}}

event: content_block_delta
data: {"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"type\": \"ev\"}}"}}

event: content_block_stop
data: {"type":"content_block_stop","index":2}

event: content_block_start
data: {"type":"content_block_start","index":3,"content_block":{"type":"tool_use","id":"toolu_2","name":"cars_get","input":{}}}

event: content_block_delta
data: {"type":"content_block_delta","index":3,"delta":{"type":"input_json_delta","partial_json":"{\"id\": 4"}}

event: content_block_stop
data: {"type":"content_block_stop","index":3}

event: content_block_start
data: {"type":"content_block_start","index":4,"content_block":{"type":"tool_use","id":"toolu_3","name":"cars_get","input":{}}}

event: content_block_stop
data: {"type":"content_block_stop","index":4}

event: message_delta
data: {"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":40}}

event: message_stop
data: {"type":"message_stop"}

`

type capture struct {
	headers http.Header
	body    map[string]any
}

func server(t *testing.T, stream string, status int) (*httptest.Server, *capture) {
	t.Helper()
	seen := &capture{}
	handler := http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		seen.headers = r.Header.Clone()
		raw, _ := io.ReadAll(r.Body)
		_ = json.Unmarshal(raw, &seen.body)
		if status != http.StatusOK {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(status)
			fmt.Fprint(w, `{"type":"error","error":{"type":"invalid_request_error","message":"bad"}}`)
			return
		}
		w.Header().Set("Content-Type", "text/event-stream")
		fmt.Fprint(w, stream)
	})
	running := httptest.NewServer(handler)
	t.Cleanup(running.Close)

	return running, seen
}

func request() panel.AIRequest {
	return panel.AIRequest{
		System: "You are the assistant.",
		Tools: []map[string]any{{
			"name":         "cars_search",
			"description":  "Search cars.",
			"input_schema": map[string]any{"type": "object", "properties": map[string]any{}},
		}},
		Messages: []json.RawMessage{json.RawMessage(`{"role":"user","content":[{"type":"text","text":"Hello"}]}`)},
	}
}

func TestTheProviderSendsTheRequestAndAccumulatesTheStream(t *testing.T) {
	running, seen := server(t, recorded, http.StatusOK)
	provider := anthropic.New(anthropic.Config{APIKey: "sk-test", Model: "claude-opus-5-5", Effort: "medium", BaseURL: running.URL})
	deltas := []string{}

	response, err := provider.Respond(context.Background(), request(), func(delta string) { deltas = append(deltas, delta) })

	if err != nil {
		t.Fatal(err)
	}
	if (seen.headers.Get("X-Api-Key") != "sk-test" && seen.headers.Get("Authorization") != "Bearer sk-test") || seen.headers.Get("Anthropic-Version") != "2026-10-21" || !strings.Contains(seen.headers.Get("Anthropic-Beta"), "server-side-fallback-2026-07-01") {
		t.Fatalf("headers = %v", seen.headers)
	}
	body := seen.body
	if body["model"] != "claude-opus-5-5" || body["max_tokens"] != float64(16000) || body["stream"] != true || body["fallbacks"] != "default" || body["system"] != "You are the assistant." {
		t.Fatalf("body = %v", body)
	}
	if body["output_config"].(map[string]any)["effort"] != "medium" || body["cache_control"].(map[string]any)["type"] != "ephemeral" {
		t.Fatalf("body = %v", body)
	}
	tool := body["tools"].([]any)[0].(map[string]any)
	if tool["name"] != "cars_search" || tool["eager_input_streaming"] != true || tool["input_schema"] == nil {
		t.Fatalf("tool = %v", tool)
	}
	if _, present := body["thinking"]; present {
		t.Fatal("thinking should be left to the model's default")
	}
	if strings.Join(deltas, "|") != "Let me |look." {
		t.Fatalf("deltas = %v", deltas)
	}
	if response.StopReason != "tool_use" || len(response.Content) != 5 {
		t.Fatalf("response = %+v", response)
	}
	want := []string{
		`{"signature":"sig-abc","thinking":"","type":"thinking"}`,
		`{"text":"Let me look.","type":"text"}`,
		`{"id":"toolu_1","input":{"filters":{"fuel_type":"ev"}},"name":"cars_search","type":"tool_use"}`,
		`{"id":"toolu_2","input":{},"name":"cars_get","type":"tool_use"}`,
		`{"id":"toolu_3","input":{},"name":"cars_get","type":"tool_use"}`,
	}
	for index, block := range response.Content {
		if string(block) != want[index] {
			t.Fatalf("block %d = %s\nwant %s", index, block, want[index])
		}
	}
	if strings.Join(response.Invalid, ",") != "toolu_2" {
		t.Fatalf("invalid = %v", response.Invalid)
	}
}

func TestTheProviderReportsAPIErrors(t *testing.T) {
	running, _ := server(t, "", http.StatusBadRequest)
	provider := anthropic.New(anthropic.Config{APIKey: "sk-test", BaseURL: running.URL})

	if _, err := provider.Respond(context.Background(), request(), func(string) {}); err == nil {
		t.Fatal("want an error")
	}
}

func TestFromEnvNeedsAKeyAndAllowsTurningItOff(t *testing.T) {
	cases := map[string]bool{
		"":                  false,
		"ANTHROPIC_API_KEY": true,
	}
	for key, want := range cases {
		values := map[string]string{}
		if key != "" {
			values[key] = "sk-test"
		}
		if got := anthropic.FromValues(values) != nil; got != want {
			t.Fatalf("%q: provider = %v, want %v", key, got, want)
		}
	}
	if anthropic.FromValues(map[string]string{"ANTHROPIC_API_KEY": "sk-test", "ADMIN_AI_PROVIDER": "none"}) != nil {
		t.Fatal("ADMIN_AI_PROVIDER=none should turn it off")
	}
}

func TestFromValuesUsesTheBaseURL(t *testing.T) {
	running, seen := server(t, recorded, http.StatusOK)
	provider := anthropic.FromValues(map[string]string{"ANTHROPIC_API_KEY": "sk-test", "ANTHROPIC_BASE_URL": running.URL})

	if _, err := provider.Respond(context.Background(), request(), func(string) {}); err != nil {
		t.Fatal(err)
	}
	if seen.headers.Get("Anthropic-Version") == "" {
		t.Fatal("the stub server never saw the request")
	}
}
