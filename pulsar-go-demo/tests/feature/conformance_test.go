package feature_test

import (
	"encoding/json"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"go.laravel.com/broadcasttest"
	"go.laravel.com/laraveltest"
	"go.laravel.com/webtest"
	"panel.local/panel"

	"app/tests"
)

type conformanceScenario struct {
	Name      string            `json:"name"`
	Method    string            `json:"method"`
	Path      string            `json:"path"`
	As        *string           `json:"as"`
	Inertia   bool              `json:"inertia"`
	Form      map[string]string `json:"form"`
	JSON      any               `json:"json"`
	Referer   string            `json:"referer"`
	Headers   map[string]string `json:"headers"`
	Follow    bool              `json:"follow"`
	Partial   []string          `json:"partial"`
	Before    []conformanceStep `json:"before"`
	Bearer    *conformanceToken `json:"bearer"`
	Languages []string          `json:"languages"`
}

type conformanceToken struct {
	As   string `json:"as"`
	Team string `json:"team"`
}

type conformanceStep struct {
	As     string `json:"as"`
	Method string `json:"method"`
	Path   string `json:"path"`
	JSON   any    `json:"json"`
}

type conformanceCapture struct {
	Status        int            `json:"status"`
	Location      *string        `json:"location"`
	Component     *string        `json:"component"`
	Props         map[string]any `json:"props"`
	LiveProps     any            `json:"live_props"`
	DeferredProps any            `json:"deferred_props"`
}

func TestConformance(t *testing.T) {
	for _, scenario := range loadConformanceScenarios(t) {
		if !slices.Contains(scenario.Languages, "go") {
			continue
		}
		t.Run(scenario.Name, func(t *testing.T) {
			writeConformanceCapture(t, scenario.Name, runConformanceScenario(t, scenario))
		})
	}
}

func loadConformanceScenarios(t *testing.T) []conformanceScenario {
	t.Helper()
	content, err := os.ReadFile(filepath.Join("..", "..", "..", "conformance", "scenarios.json"))
	if err != nil {
		t.Fatal(err)
	}
	var scenarios []conformanceScenario
	if err := json.Unmarshal(content, &scenarios); err != nil {
		t.Fatal(err)
	}

	return scenarios
}

func runConformanceScenario(t *testing.T, scenario conformanceScenario) conformanceCapture {
	t.Helper()
	client := tests.New(t, laraveltest.Env(reverbEnv))
	broadcasttest.New(client)
	client = client.Seed("fleet").WithoutRedirects()
	for _, step := range scenario.Before {
		user := fleetUser(t, client.Context(), step.As)
		response := sendConformanceRequest(client.NewBrowser().ActingAs(&user), conformanceScenario{Method: step.Method, Path: step.Path, JSON: step.JSON})
		if response.Status >= http.StatusBadRequest {
			t.Fatalf("%s %s before %s answered %d: %s", step.Method, step.Path, scenario.Name, response.Status, response.Body)
		}
	}
	if scenario.As != nil {
		user := fleetUser(t, client.Context(), *scenario.As)
		client = client.ActingAs(&user)
	}
	if scenario.Bearer != nil {
		owner := fleetUser(t, client.Context(), scenario.Bearer.As)
		token, err := panel.IssueToken(client.Context(), itoa(owner.ID), scenario.Bearer.Team, "Conformance")
		if err != nil {
			t.Fatal(err)
		}
		client = client.WithHeader("Authorization", "Bearer "+token)
	}
	if scenario.Referer != "" {
		client = client.From(scenario.Referer)
	}
	if scenario.Inertia {
		client = withInertia(client)
	}
	for name, value := range scenario.Headers {
		client = client.WithHeader(name, value)
	}
	if len(scenario.Partial) > 0 {
		client = client.
			WithHeader("X-Inertia-Partial-Data", strings.Join(scenario.Partial, ",")).
			WithHeader("X-Inertia-Partial-Component", "Panel/ResourceDetail")
	}

	response := sendConformanceRequest(client, scenario)
	capture := conformanceCapture{Status: response.Status, Location: normalizeLocation(response.Header.Get("Location"))}
	if scenario.Follow && capture.Location != nil {
		response = withInertia(client).Get(*capture.Location)
	}
	if response.Status == http.StatusOK && strings.Contains(response.Header.Get("Content-Type"), "text/csv") {
		capture.Props = map[string]any{"csv": response.Body}

		return capture
	}
	if answer, isRPC := readRPCAnswer(response.Body); isRPC {
		capture.Props = map[string]any{"rpc": answer}

		return capture
	}
	if answer, isPlain := readPlainJSON(response); isPlain {
		capture.Props = map[string]any{"json": answer}

		return capture
	}
	if strings.Contains(response.Header.Get("Content-Type"), "application/json") || scenario.Inertia || scenario.Follow {
		capture.Component, capture.Props, capture.LiveProps = readConformancePage(response.Body)
		capture.DeferredProps = readDeferredProps(response.Body)
	}

	return capture
}

func sendConformanceRequest(client *laraveltest.Client, scenario conformanceScenario) *webtest.Response {
	switch scenario.Method {
	case http.MethodDelete:
		return client.Delete(scenario.Path)
	case http.MethodPut:
		if scenario.JSON != nil {
			return client.PutJSON(scenario.Path, scenario.JSON)
		}

		return client.Put(scenario.Path, formValues(scenario.Form))
	case http.MethodPost:
		if scenario.JSON != nil {
			return client.PostJSON(scenario.Path, scenario.JSON)
		}

		return client.Post(scenario.Path, formValues(scenario.Form))
	}

	return client.Get(scenario.Path)
}

func withInertia(client *laraveltest.Client) *laraveltest.Client {
	return client.WithHeader("X-Inertia", "true").WithHeader("X-Inertia-Version", panel.AssetVersion())
}

func formValues(form map[string]string) url.Values {
	values := url.Values{}
	for key, value := range form {
		values.Set(key, value)
	}

	return values
}

func normalizeLocation(location string) *string {
	if location == "" {
		return nil
	}
	if strings.HasPrefix(location, "http") {
		parsed, err := url.Parse(location)
		if err == nil {
			location = parsed.RequestURI()
		}
	}

	return &location
}

func readPlainJSON(response *webtest.Response) (any, bool) {
	if response.Status != http.StatusOK || !strings.Contains(response.Header.Get("Content-Type"), "application/json") {
		return nil, false
	}
	var payload map[string]any
	if err := json.Unmarshal([]byte(response.Body), &payload); err != nil {
		return nil, false
	}
	if _, isPage := payload["component"]; isPage {
		return nil, false
	}

	return normalizeTimestamps(payload), true
}

func readRPCAnswer(body string) (any, bool) {
	var payload map[string]any
	if err := json.Unmarshal([]byte(body), &payload); err != nil || payload["jsonrpc"] != "2.0" {
		return nil, false
	}

	return normalizeTimestamps(payload), true
}

func readDeferredProps(body string) any {
	var payload struct {
		DeferredProps map[string][]string `json:"deferredProps"`
	}
	if err := json.Unmarshal([]byte(body), &payload); err != nil || payload.DeferredProps == nil {
		return nil
	}
	for _, props := range payload.DeferredProps {
		slices.Sort(props)
	}

	return payload.DeferredProps
}

func readConformancePage(body string) (*string, map[string]any, any) {
	var payload map[string]any
	if err := json.Unmarshal([]byte(body), &payload); err != nil {
		return nil, nil, nil
	}
	live := payload["liveProps"]

	props, _ := payload["props"].(map[string]any)
	if props == nil {
		props = map[string]any{}
		if errors, ok := payload["errors"]; ok {
			props["errors"] = errors
		}
		if message, ok := payload["message"]; ok {
			props["message"] = message
		}
	}
	if _, ok := props["errors"]; !ok {
		props["errors"] = map[string]any{}
	}
	if flash, ok := payload["flash"]; ok {
		props["flash"] = flash
	} else if _, ok := props["flash"]; !ok {
		props["flash"] = map[string]any{}
	}

	component, _ := payload["component"].(string)
	if component == "" {
		return nil, normalizeTimestamps(props).(map[string]any), live
	}

	return &component, normalizeTimestamps(props).(map[string]any), live
}

var contractUUID = regexp.MustCompile(`^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$`)

var contractTimestamp = regexp.MustCompile(`^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$`)

func normalizeTimestamps(value any) any {
	switch typed := value.(type) {
	case map[string]any:
		for key, item := range typed {
			typed[key] = normalizeTimestamps(item)
		}

		return typed
	case []any:
		for index, item := range typed {
			typed[index] = normalizeTimestamps(item)
		}

		return typed
	case string:
		if contractTimestamp.MatchString(typed) {
			return "1970-01-01T00:00:00Z"
		}
		if contractUUID.MatchString(typed) {
			return "00000000-0000-0000-0000-000000000000"
		}

		return typed
	}

	return value
}

func writeConformanceCapture(t *testing.T, name string, capture conformanceCapture) {
	t.Helper()
	directory := os.Getenv("PANEL_CAPTURE_DIR")
	if directory == "" {
		directory = t.TempDir()
	}
	directory = filepath.Join(directory, "go")
	if err := os.MkdirAll(directory, 0o755); err != nil {
		t.Fatal(err)
	}
	content, err := json.MarshalIndent(capture, "", "  ")
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(directory, name+".json"), content, 0o644); err != nil {
		t.Fatal(err)
	}
}
