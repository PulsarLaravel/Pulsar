package panel

import (
	"context"
	"fmt"
	"net/url"

	"go.laravel.com/model"
	"go.laravel.com/pagination"
)

type Lens[M, U any] struct {
	Key     string
	Label   string
	Query   func(ctx context.Context, as *U, query *model.Builder[M]) (*model.Builder[M], error)
	OrderBy []Order
	Fields  []Field
}

type Order struct {
	column     string
	descending bool
}

func Asc(column string) Order {
	return Order{column: column}
}

func Desc(column string) Order {
	return Order{column: column, descending: true}
}

func narrowed[M any](query *model.Builder[M], apply func(group *model.Builder[M]) (*model.Builder[M], error)) (*model.Builder[M], error) {
	var failure error
	grouped := query.WhereGroup(func(group *model.Builder[M]) *model.Builder[M] {
		result, err := apply(group)
		if err != nil {
			failure = err

			return group
		}

		return result
	})

	return grouped, failure
}

func (lens Lens[M, U]) ordered(query *model.Builder[M]) *model.Builder[M] {
	for _, order := range lens.OrderBy {
		if order.descending {
			query = query.OrderByDesc(order.column)
			continue
		}
		query = query.OrderBy(order.column)
	}

	return query
}

func (res Resource[M, U]) validateLenses() error {
	seen := map[string]bool{}
	for _, lens := range res.Lenses {
		if !resourceKey.MatchString(lens.Key) {
			return fmt.Errorf("panel: lens key %q on %q must start with a lowercase letter and use only lowercase letters, digits and dashes", lens.Key, res.Key)
		}
		if seen[lens.Key] {
			return fmt.Errorf("panel: two lenses on %q use the key %q", res.Key, lens.Key)
		}
		seen[lens.Key] = true
		if lens.Query == nil {
			return fmt.Errorf("panel: lens %q on %q has no query", lens.Key, res.Key)
		}
		for _, order := range lens.OrderBy {
			if _, ok := columnsOf[M]()[order.column]; !ok {
				return fmt.Errorf("panel: lens %q on %q orders by %q, which isn't a column", lens.Key, res.Key, order.column)
			}
		}
		if lens.Fields == nil {
			continue
		}
		view := Resource[M, U]{Key: res.Key, Name: res.Name, Fields: lens.Fields}
		if err := view.Validate(); err != nil {
			return err
		}
	}

	return nil
}

func (res Resource[M, U]) lens(ctx context.Context, key, search string, page pagination.Page, params url.Values) (map[string]any, bool, error) {
	for _, lens := range res.Lenses {
		if lens.Key != key {
			continue
		}
		props, err := res.list(ctx, search, page, params, &lens)
		if err != nil {
			return nil, true, err
		}
		props["lens"] = map[string]any{"key": lens.Key, "label": lens.Label}

		return props, true, nil
	}

	return nil, false, nil
}

func (res Resource[M, U]) lensLinks(ctx context.Context) []map[string]any {
	links := []map[string]any{}
	for _, lens := range res.Lenses {
		links = append(links, map[string]any{
			"key":   lens.Key,
			"label": lens.Label,
			"href":  fmt.Sprintf("%s/resources/%s/lenses/%s", installed(ctx).options.Path, res.Key, lens.Key),
		})
	}

	return links
}
