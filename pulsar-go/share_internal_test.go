package panel

import "testing"

func TestAppSharedPropsCannotOverridePanelKeys(t *testing.T) {
	merged := mergeShared(
		map[string]any{"panel": map[string]any{"path": "/admin"}, "auth": "panel", "navigation": []any{}},
		map[string]any{"panel": "x", "auth": "x", "navigation": "x", "support_email": "help@fleet.test"},
	)

	if merged["support_email"] != "help@fleet.test" {
		t.Fatalf("app prop support_email missing: %v", merged)
	}
	if merged["auth"] != "panel" || merged["navigation"] == "x" || merged["panel"] == "x" {
		t.Fatalf("app props overrode panel keys: %v", merged)
	}
}
