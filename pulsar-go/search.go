package panel

import (
	"context"
	"fmt"
	"reflect"
	"strings"
	"unicode/utf8"

	"go.laravel.com/web"
)

const (
	globalSearchMinimum = 2
	globalSearchLimit   = 5
	globalSearchBatch   = 25
	globalSearchScan    = 200
)

func (p *Panel) globalSearch(r *web.Request) *web.Response {
	term := strings.TrimSpace(r.URL.Query().Get("q"))
	groups := []map[string]any{}
	if utf8.RuneCountInString(term) < globalSearchMinimum {
		return web.JSON(map[string]any{"query": term, "groups": groups})
	}
	ctx := r.Context()
	for _, definition := range p.options.Resources {
		results, err := definition.globalSearch(ctx, term)
		if err != nil {
			return web.Fail(err)
		}
		if len(results) == 0 {
			continue
		}
		groups = append(groups, map[string]any{
			"resource": map[string]any{"key": definition.ResourceKey(), "label": definition.ResourceLabel()},
			"results":  results,
		})
	}

	return web.JSON(map[string]any{"query": term, "groups": groups})
}

func (res Resource[M, U]) globalSearch(ctx context.Context, term string) ([]map[string]any, error) {
	if res.HideFromGlobalSearch || len(res.searchableAttributes()) == 0 {
		return nil, nil
	}
	listed, err := res.listed(ctx)
	if err != nil || !listed {
		return nil, err
	}
	columns := columnsOf[M]()
	results := []map[string]any{}
	for offset := 0; offset < globalSearchScan; offset += globalSearchBatch {
		query, err := res.scoped(ctx)
		if err != nil {
			return nil, err
		}
		records, err := sorted(res.searched(ctx, query, term), sortOf(nil, "", "", res.OrderBy)).Limit(globalSearchBatch).Offset(offset).Get(ctx)
		if err != nil {
			return nil, err
		}
		for _, record := range records {
			visible, err := res.allows(ctx, res.Policy.View, &record)
			if err != nil {
				return nil, err
			}
			if !visible {
				continue
			}
			id := reflect.ValueOf(record).FieldByIndex(columns["id"]).Int()
			results = append(results, map[string]any{
				"id":    id,
				"title": res.title(record),
				"href":  fmt.Sprintf("%s/resources/%s/%d", panelPath(ctx), res.Key, id),
			})
			if len(results) == globalSearchLimit {
				return results, nil
			}
		}
		if len(records) < globalSearchBatch {
			break
		}
	}

	return results, nil
}
