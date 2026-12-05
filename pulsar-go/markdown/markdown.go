package markdown

import (
	spatiemarkdown "github.com/spatie/laravel-markdown-go"

	"panel.local/panel"
)

func Install(options *panel.Options, changes ...func(*spatiemarkdown.Options)) error {
	renderer, err := spatiemarkdown.NewRenderer(changes...)
	if err != nil {
		return err
	}
	options.RenderMarkdown = renderer.ToHTML

	return nil
}
