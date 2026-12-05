# Markdown

`panel.Markdown("Notes", "notes")` stores Markdown in a column. Admins edit the source in a textarea. The detail page
shows the rendered HTML when the panel has a renderer, and the plain source otherwise.

## Rendering with laravel-markdown

The `panel.local/panel/markdown` package renders with
[laravel-markdown](https://github.com/spatie/laravel-markdown-go). Install it in your panel configuration:

```go
import "panel.local/panel/markdown"

func integrate(options *panel.Options) {
	if err := markdown.Install(options); err != nil {
		panic(err)
	}
}
```

It uses laravel-markdown's safe defaults: raw HTML in the source and unsafe links such as `javascript:` never reach the
page. Pass option changes to adjust rendering, for example `markdown.Install(options, func(o *spatiemarkdown.Options)
{ o.HighlightCode = false })`. Never turn on `UnsafeHTML`: the panel inserts the rendered HTML into the page as is.

## Your own renderer

Set `Options.RenderMarkdown` to any `func(ctx context.Context, source string) (string, error)`. Whatever it returns
is inserted into the detail page as HTML, so it must sanitise its output.
