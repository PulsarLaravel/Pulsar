package panel_test

import (
	"testing"

	"panel.local/panel"
)

func TestMessageValidateChecksTheActionURL(t *testing.T) {
	cases := map[string]bool{
		"/admin/x":              true,
		"https://example.com/x": true,
		"http://example.com":    true,
		"HTTPS://example.com":   true,
		"//evil.com":            false,
		`/\evil.com`:            false,
		"/\t/evil.com":          false,
		"/a\nb":                 false,
		"/a\x7fb":               false,
		`https://a.com/\b`:      false,
		"javascript:alert(1)":   false,
		"":                      false,
	}
	for url, ok := range cases {
		err := panel.Message{Text: "Hi", Action: &panel.NotificationAction{Label: "Go", URL: url}}.Validate()
		if (err == nil) != ok {
			t.Errorf("Validate(%q) = %v, want ok=%v", url, err, ok)
		}
	}
}
