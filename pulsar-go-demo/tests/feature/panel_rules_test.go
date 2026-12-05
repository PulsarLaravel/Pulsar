package feature_test

import (
	"strings"
	"testing"

	"app/tests"
)

func TestALocationRefusesAnUnknownTimezone(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	body := client.ActingAs(&admin).PutJSON("/admin/resources/locations/1", map[string]any{"timezone": "Mars/Base"}).AssertUnprocessable().Body

	expectInvalid(t, body, "timezone", "The timezone field must be a valid timezone.")
}

func TestALocationAcceptsAKnownTimezone(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PutJSON("/admin/resources/locations/1", map[string]any{"timezone": "Europe/London"}).AssertRedirect("/admin/resources/locations/1")
	client.ActingAs(&admin).PutJSON("/admin/resources/locations/1", map[string]any{"phone": "+44 20 5550 0100"}).AssertRedirect("/admin/resources/locations/1")
}

func TestToolsRunFieldRules(t *testing.T) {
	client := clientWithMCP(t)
	token := issueToken(t, client, "admin@fleet.test", "0")

	outcome := callTool(t, client, token, "locations_update", map[string]any{"id": 1, "timezone": "Mars/Base"})

	if !outcome.failed || !strings.Contains(outcome.content, "The timezone field must be a valid timezone.") {
		t.Fatalf("outcome = %+v", outcome)
	}
}
