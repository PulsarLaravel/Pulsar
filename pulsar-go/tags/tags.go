package tags

import (
	"context"
	"fmt"
	"strconv"

	spatietags "github.com/spatie/laravel-tags-go"
	"go.laravel.com/model"

	"panel.local/panel"
)

func Field[M any](label, attribute, tagType string) panel.Field {
	return panel.Tags[M](label, attribute, func(ctx context.Context) ([]string, error) {
		return Names(ctx, tagType)
	}, func(ctx context.Context, record M) ([]string, error) {
		return attached(ctx, record, tagType)
	}, func(ctx context.Context, record M, names []string) error {
		owner, err := ownerOf(record)
		if err != nil {
			return err
		}

		return spatietags.From(ctx).SyncWithType(ctx, owner, spatietags.Names(names...), selection(tagType))
	})
}

func Filter[M, U any](key, label, tagType string) panel.Filter[M, U] {
	return panel.SelectFilter(key, label, func(ctx context.Context) ([]panel.Option, error) {
		manager := spatietags.From(ctx)
		found, err := manager.Query(selection(tagType)).Get(ctx)
		if err != nil {
			return nil, err
		}
		options := make([]panel.Option, 0, len(found))
		for _, tag := range found {
			options = append(options, panel.Option{Value: tag.ID, Label: tag.Name.V[manager.Locale()]})
		}

		return options, nil
	}, func(ctx context.Context, _ *U, query *model.Builder[M], value string) (*model.Builder[M], error) {
		id, err := strconv.ParseInt(value, 10, 64)
		if err != nil {
			return query.WhereRaw("1 = 0"), nil
		}

		return spatietags.From(ctx).Filter(ctx, query, "id", model.MorphName[M](), []spatietags.Ref{{ID: id}}, selection(tagType), spatietags.Any)
	})
}

func Names(ctx context.Context, tagType string) ([]string, error) {
	manager := spatietags.From(ctx)
	found, err := manager.Query(selection(tagType)).Get(ctx)
	if err != nil {
		return nil, err
	}

	return namesOf(manager, found), nil
}

func attached[M any](ctx context.Context, record M, tagType string) ([]string, error) {
	owner, err := ownerOf(record)
	if err != nil {
		return nil, err
	}
	manager := spatietags.From(ctx)
	found, err := manager.Tags(owner, selection(tagType)).Get(ctx)
	if err != nil {
		return nil, err
	}

	return namesOf(manager, found), nil
}

func namesOf(manager *spatietags.Manager[spatietags.Tag], found []spatietags.Tag) []string {
	names := make([]string, 0, len(found))
	for _, tag := range found {
		names = append(names, tag.Name.V[manager.Locale()])
	}

	return names
}

func ownerOf[M any](record M) (spatietags.Owner, error) {
	key, ok := model.Keys([]M{record})[0].(int64)
	if !ok {
		return spatietags.Owner{}, fmt.Errorf("panel: tags need an int64 key on %s", model.MorphName[M]())
	}

	return spatietags.Owner{Type: model.MorphName[M](), ID: key}, nil
}

func selection(tagType string) spatietags.Selection {
	return spatietags.Selection{Type: &tagType}
}
