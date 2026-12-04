package panel_test

import (
	"testing"

	"panel.local/panel"
)

func TestPrefixNormalizes(t *testing.T) {
	cases := map[string]string{
		"":             "/admin",
		"admin/":       "/admin",
		"/backoffice/": "/backoffice",
		"/a/b":         "/a/b",
	}
	for input, want := range cases {
		if got := panel.NormalizePath(input); got != want {
			t.Errorf("NormalizePath(%q) = %q, want %q", input, got, want)
		}
	}
}
