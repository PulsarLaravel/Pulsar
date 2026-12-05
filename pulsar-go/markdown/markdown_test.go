package markdown_test

import (
	"context"
	"strings"
	"testing"

	"panel.local/panel"
	"panel.local/panel/markdown"
)

func installed(t *testing.T) func(ctx context.Context, source string) (string, error) {
	t.Helper()
	options := panel.Options{}
	if err := markdown.Install(&options); err != nil {
		t.Fatal(err)
	}
	if options.RenderMarkdown == nil {
		t.Fatal("Install left RenderMarkdown unset")
	}

	return options.RenderMarkdown
}

func TestInstallRendersMarkdown(t *testing.T) {
	html, err := installed(t)(context.Background(), "## Service\n\nOil **changed**.")
	if err != nil {
		t.Fatal(err)
	}

	if !strings.Contains(html, `<h2 id="service">Service</h2>`) || !strings.Contains(html, "<strong>changed</strong>") {
		t.Fatalf("html = %q", html)
	}
}

func TestScriptsAndJavascriptLinksNeverRender(t *testing.T) {
	html, err := installed(t)(context.Background(), "<script>alert(1)</script>\n\n[x](javascript:alert(1)) <img src=x onerror=alert(1)>")
	if err != nil {
		t.Fatal(err)
	}

	for _, unsafe := range []string{"<script", "javascript:", "onerror", "<img"} {
		if strings.Contains(html, unsafe) {
			t.Fatalf("html = %q, contains %s", html, unsafe)
		}
	}
}
