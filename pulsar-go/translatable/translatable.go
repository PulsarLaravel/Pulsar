package translatable

import (
	"context"

	spatie "github.com/spatie/laravel-translatable-go"

	"panel.local/panel"
)

type translatableModel[M any] interface {
	*M
	spatie.Model
}

func Text[M any, P translatableModel[M]](label, attribute string) panel.Field {
	return panel.Translatable(panel.Text(label, attribute), display[M, P](attribute))
}

func Markdown[M any, P translatableModel[M]](label, attribute string) panel.Field {
	return panel.Translatable(panel.Markdown(label, attribute), display[M, P](attribute))
}

func display[M any, P translatableModel[M]](attribute string) func(ctx context.Context, record M) (any, error) {
	return func(ctx context.Context, record M) (any, error) {
		config := *spatie.From(ctx)

		return spatie.For(P(&record), config).GetTranslation(ctx, attribute, config.Locale, true)
	}
}
