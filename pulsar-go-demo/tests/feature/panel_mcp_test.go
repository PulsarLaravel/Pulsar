package feature_test

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"regexp"
	"strings"
	"testing"

	"go.laravel.com/db"
	"go.laravel.com/laraveltest"
	"go.laravel.com/webtest"
	"panel.local/panel"

	"app/models"
)

type storedToken struct {
	ID         int64   `db:"id"`
	UserID     string  `db:"user_id"`
	TeamID     *string `db:"team_id"`
	Name       string  `db:"name"`
	TokenHash  string  `db:"token_hash"`
	LastUsedAt *string `db:"last_used_at"`
}

func clientWithMCP(t *testing.T) *laraveltest.Client {
	t.Helper()

	return clientWithPanel(t, func(options *panel.Options) {
		options.MCP = panel.MCP[models.User]()
	})
}

func clientWithoutMCP(t *testing.T) *laraveltest.Client {
	t.Helper()

	return clientWithPanel(t, func(options *panel.Options) {
		options.MCP = nil
	})
}

func issueToken(t *testing.T, client *laraveltest.Client, email, team string) string {
	t.Helper()
	user := fleetUser(t, client.Context(), email)
	token, err := panel.IssueToken(client.Context(), itoa(user.ID), team, "Test")
	if err != nil {
		t.Fatal(err)
	}

	return token
}

func storedTokens(t *testing.T, client *laraveltest.Client) []storedToken {
	t.Helper()
	tokens, err := db.Table("panel_tokens").OrderBy("id").Get[storedToken](client.Context())
	if err != nil {
		t.Fatal(err)
	}

	return tokens
}

func mcpCall(client *laraveltest.Client, token string, body any) *webtest.Response {
	request := client
	if token != "" {
		request = client.WithHeader("Authorization", "Bearer "+token)
	}

	return request.PostJSON("/admin/mcp", body)
}

func mcpRaw(client *laraveltest.Client, token, body string) *webtest.Response {
	return client.WithHeader("Authorization", "Bearer "+token).PostBody("/admin/mcp", "application/json", []byte(body))
}

func rpc(method string, params any) map[string]any {
	message := map[string]any{"jsonrpc": "2.0", "id": 1, "method": method}
	if params != nil {
		message["params"] = params
	}

	return message
}

func rpcAnswer(t *testing.T, response *webtest.Response) map[string]any {
	t.Helper()
	var answer map[string]any
	if err := json.Unmarshal([]byte(response.Body), &answer); err != nil {
		t.Fatalf("answer %q: %v", response.Body, err)
	}

	return answer
}

func rpcErrorCode(t *testing.T, response *webtest.Response) float64 {
	t.Helper()
	failure, ok := rpcAnswer(t, response)["error"].(map[string]any)
	if !ok {
		t.Fatalf("no error in %s", response.Body)
	}

	return failure["code"].(float64)
}

func TestTokensPageIssuesListsAndRevokes(t *testing.T) {
	client := clientWithMCP(t)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).WithoutRedirects().From("/admin/tokens").PostJSON("/admin/tokens", map[string]any{"name": "Laptop"}).AssertRedirect("/admin/tokens")
	response := withInertia(client.ActingAs(&admin)).Get("/admin/tokens").AssertOK()

	var page struct {
		Component string         `json:"component"`
		Props     map[string]any `json:"props"`
		Flash     map[string]any `json:"flash"`
	}
	if err := json.Unmarshal([]byte(response.Body), &page); err != nil {
		t.Fatal(err)
	}
	plain, _ := page.Flash["token"].(string)
	if !regexp.MustCompile(`^panel_[0-9a-f]{40}$`).MatchString(plain) {
		t.Fatalf("flash token = %q", plain)
	}
	stored := storedTokens(t, client)
	digest := sha256.Sum256([]byte(plain))
	if len(stored) != 1 || stored[0].TokenHash != hex.EncodeToString(digest[:]) || stored[0].UserID != itoa(admin.ID) {
		t.Fatalf("stored = %+v", stored)
	}
	listed := page.Props["tokens"].([]any)
	first := listed[0].(map[string]any)
	if page.Component != "Panel/Tokens" || len(listed) != 1 || first["name"] != "Laptop" || first["team"] != "All companies" || first["last_used_at"] != nil {
		t.Fatalf("page = %s", response.Body)
	}
	if !strings.HasSuffix(page.Props["mcp_url"].(string), "/admin/mcp") {
		t.Fatalf("mcp_url = %v", page.Props["mcp_url"])
	}
	if strings.Contains(response.Body, plain) && page.Flash["token"] == nil {
		t.Fatal("the plain token leaked into the props")
	}
	validatePageProps(t, "tokens", page.Props)

	client.ActingAs(&admin).WithoutRedirects().From("/admin/tokens").Delete("/admin/tokens/" + itoa(int64(first["id"].(float64)))).AssertRedirect("/admin/tokens")
	if remaining := storedTokens(t, client); len(remaining) != 0 {
		t.Fatalf("remaining = %+v", remaining)
	}
}

func TestTokensNeedANameOfAtMostSixtyCharacters(t *testing.T) {
	client := clientWithMCP(t)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	blank := client.ActingAs(&admin).PostJSON("/admin/tokens", map[string]any{"name": " "}).AssertUnprocessable().Body
	long := client.ActingAs(&admin).PostJSON("/admin/tokens", map[string]any{"name": strings.Repeat("x", 61)}).AssertUnprocessable().Body

	if !strings.Contains(blank, "The name field is required.") || !strings.Contains(long, "The name field must not be greater than 60 characters.") {
		t.Fatalf("blank %s, long %s", blank, long)
	}
	if len(storedTokens(t, client)) != 0 {
		t.Fatal("an invalid token was saved")
	}
}

func TestAnAdminCanOnlyRevokeTheirOwnTokens(t *testing.T) {
	client := clientWithMCP(t)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	issueToken(t, client, "coordinator@acme.test", "1")
	theirs := storedTokens(t, client)[0]

	client.ActingAs(&admin).Delete("/admin/tokens/" + itoa(theirs.ID)).AssertNotFound()
	page := visitPanelPage(t, client.ActingAs(&admin), "/admin/tokens")

	if len(storedTokens(t, client)) != 1 || len(page.Props["tokens"].([]any)) != 0 {
		t.Fatal("another admin's token was revoked or listed")
	}
}

func TestTokensAndMCPNeedMCPEnabled(t *testing.T) {
	with := clientWithMCP(t)
	without := clientWithoutMCP(t)
	admin := fleetUser(t, with.Context(), "admin@fleet.test")
	other := fleetUser(t, without.Context(), "admin@fleet.test")

	enabled := visitPanelPage(t, with.ActingAs(&admin), "/admin")
	disabled := visitPanelPage(t, without.ActingAs(&other), "/admin")
	without.ActingAs(&other).Get("/admin/tokens").AssertNotFound()
	mcpCall(without, "panel_0000000000000000000000000000000000000000", rpc("ping", nil)).AssertNotFound()

	if enabled.Props["panel"].(map[string]any)["tokens_url"] != "/admin/tokens" {
		t.Fatalf("panel = %v", enabled.Props["panel"])
	}
	if disabled.Props["panel"].(map[string]any)["tokens_url"] != nil {
		t.Fatalf("panel = %v", disabled.Props["panel"])
	}
}

func TestMCPNeedsAValidToken(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")

	missing := mcpCall(client, "", rpc("ping", nil)).AssertUnauthorized()
	wrong := mcpCall(client, "panel_"+strings.Repeat("0", 40), rpc("ping", nil)).AssertUnauthorized()
	if missing.Header.Get("WWW-Authenticate") != "Bearer" || wrong.Header.Get("WWW-Authenticate") != "Bearer" {
		t.Fatalf("WWW-Authenticate = %q and %q", missing.Header.Get("WWW-Authenticate"), wrong.Header.Get("WWW-Authenticate"))
	}

	mcpCall(client, token, rpc("ping", nil)).AssertOK()
	if storedTokens(t, client)[0].LastUsedAt == nil {
		t.Fatal("last_used_at wasn't set")
	}

	if _, err := db.Table("panel_tokens").Delete(client.Context()); err != nil {
		t.Fatal(err)
	}
	mcpCall(client, token, rpc("ping", nil)).AssertUnauthorized()
}

func TestMCPKeepsToTheGateAndTheTokensTeam(t *testing.T) {
	client := clientWithMCP(t)
	outsider := issueToken(t, client, "jane@acme.test", "1")
	stale := issueToken(t, client, "coordinator@acme.test", "2")
	good := issueToken(t, client, "coordinator@acme.test", "1")

	mcpCall(client, outsider, rpc("ping", nil)).AssertForbidden()
	mcpCall(client, stale, rpc("ping", nil)).AssertForbidden()
	mcpCall(client, good, rpc("ping", nil)).AssertOK()
}

func TestMCPAnswersOnlyPost(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")

	client.WithHeader("Authorization", "Bearer "+token).Get("/admin/mcp").AssertStatus(405)
	client.WithHeader("Authorization", "Bearer "+token).Delete("/admin/mcp").AssertStatus(405)
}

func TestInitializeNegotiatesTheProtocolVersion(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")

	known := rpcAnswer(t, mcpCall(client, token, rpc("initialize", map[string]any{"protocolVersion": "2025-06-18", "capabilities": map[string]any{}, "clientInfo": map[string]any{"name": "test", "version": "1"}})).AssertOK())
	unknown := rpcAnswer(t, mcpCall(client, token, rpc("initialize", map[string]any{"protocolVersion": "1999-01-01"})).AssertOK())

	result := known["result"].(map[string]any)
	if known["jsonrpc"] != "2.0" || known["id"] != float64(1) || result["protocolVersion"] != "2025-06-18" {
		t.Fatalf("known = %v", known)
	}
	if result["serverInfo"].(map[string]any)["name"] != "Fleet Go" || result["serverInfo"].(map[string]any)["version"] != "0.1.0" {
		t.Fatalf("serverInfo = %v", result["serverInfo"])
	}
	tools := result["capabilities"].(map[string]any)["tools"].(map[string]any)
	if tools["listChanged"] != false {
		t.Fatalf("capabilities = %v", result["capabilities"])
	}
	if unknown["result"].(map[string]any)["protocolVersion"] != "2025-11-25" {
		t.Fatalf("unknown = %v", unknown)
	}
}

func TestMCPAnswersPingNotificationsAndErrors(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")

	ping := rpcAnswer(t, mcpCall(client, token, map[string]any{"jsonrpc": "2.0", "id": "abc", "method": "ping"}).AssertOK())
	notified := mcpCall(client, token, map[string]any{"jsonrpc": "2.0", "method": "notifications/initialized"})
	listed := rpcAnswer(t, mcpCall(client, token, rpc("tools/list", nil)).AssertOK())

	if ping["id"] != "abc" || len(ping["result"].(map[string]any)) != 0 {
		t.Fatalf("ping = %v", ping)
	}
	if notified.Status != 202 || notified.Body != "" {
		t.Fatalf("notification answered %d %q", notified.Status, notified.Body)
	}
	if _, ok := listed["result"].(map[string]any)["tools"].([]any); !ok {
		t.Fatalf("tools/list = %v", listed)
	}

	cases := []struct {
		name   string
		body   string
		status int
		code   float64
	}{
		{"parse", `{"jsonrpc":`, 400, -32700},
		{"batch", `[{"jsonrpc":"2.0","id":1,"method":"ping"}]`, 400, -32600},
		{"no version", `{"id":1,"method":"ping"}`, 400, -32600},
		{"not an object", `"ping"`, 400, -32600},
		{"unknown method", `{"jsonrpc":"2.0","id":1,"method":"resources/list"}`, 200, -32601},
		{"unknown tool", `{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"nothing","arguments":{}}}`, 200, -32602},
		{"bad arguments", `{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"vehicles_get","arguments":[1]}}`, 200, -32602},
	}
	if response := mcpRaw(client, token, `{"jsonrpc":`); response.Status != 400 {
		t.Fatalf("parse: %d %s", response.Status, response.Body)
	}
	for _, check := range cases[1:] {
		response := mcpRaw(client, token, check.body)
		if response.Status != check.status || rpcErrorCode(t, response) != check.code {
			t.Fatalf("%s: %d %s", check.name, response.Status, response.Body)
		}
	}
}
