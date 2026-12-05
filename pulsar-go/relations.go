package panel

import (
	"context"
	"fmt"
	"reflect"
	"slices"
	"strings"

	laravel "go.laravel.com"
)

func BelongsTo(label, attribute, resourceKey string) Field {
	return Field{component: "belongs_to", label: label, attribute: attribute, related: resourceKey}
}

func relatedValue(id int64, titles map[int64]string, viewable map[int64]bool, href string) map[string]any {
	title, inScope := titles[id]
	if !inScope {
		return map[string]any{"id": id, "title": nil, "href": nil}
	}
	if !viewable[id] {
		return map[string]any{"id": id, "title": title, "href": nil}
	}

	return map[string]any{"id": id, "title": title, "href": href}
}

func validateRelations(definitions []ResourceDefinition) error {
	byKey := make(map[string]ResourceDefinition, len(definitions))
	for _, definition := range definitions {
		byKey[definition.ResourceKey()] = definition
	}
	for _, definition := range definitions {
		for _, field := range definition.fieldList() {
			if field.related == "" {
				continue
			}
			target, ok := byKey[field.related]
			if !ok {
				return fmt.Errorf("panel: field %q on %q belongs to unknown resource %q", field.attribute, definition.ResourceKey(), field.related)
			}
			if target.userType() != definition.userType() {
				return fmt.Errorf("panel: field %q on %q belongs to %q, whose user type differs", field.attribute, definition.ResourceKey(), field.related)
			}
		}
	}

	return nil
}

func installed(ctx context.Context) *Panel {
	return laravel.ServicesOf[*Panel](ctx)
}

func relatedResource(ctx context.Context, key string) (ResourceDefinition, string, error) {
	panel := installed(ctx)
	target, ok := panel.registry[key]
	if !ok {
		return nil, "", fmt.Errorf("panel: no resource %q is registered", key)
	}

	return target, panel.options.Path + "/resources/" + key, nil
}

func (res Resource[M, U]) fieldList() []Field {
	return res.Fields
}

func (res Resource[M, U]) userType() reflect.Type {
	return reflect.TypeFor[U]()
}

func (res Resource[M, U]) related(ctx context.Context, ids []int64) (map[int64]string, map[int64]bool, error) {
	titles := make(map[int64]string, len(ids))
	viewable := make(map[int64]bool, len(ids))
	if len(ids) == 0 {
		return titles, viewable, nil
	}
	query, err := res.scoped(ctx)
	if err != nil {
		return nil, nil, err
	}
	records, err := query.WhereIn("id", ids).Get(ctx)
	if err != nil {
		return nil, nil, err
	}
	for _, record := range records {
		id := res.idOf(record)
		titles[id] = res.title(record)
		allowed, err := res.allows(ctx, res.Policy.View, &record)
		if err != nil {
			return nil, nil, err
		}
		viewable[id] = allowed
	}

	return titles, viewable, nil
}

func (res Resource[M, U]) inScope(ctx context.Context, id int64) (bool, error) {
	query, err := res.scoped(ctx)
	if err != nil {
		return false, err
	}

	return query.WhereEq("id", id).Exists(ctx)
}

func (res Resource[M, U]) relationOptions(ctx context.Context) ([]Option, error) {
	query, err := res.scoped(ctx)
	if err != nil {
		return nil, err
	}
	records, err := query.Get(ctx)
	if err != nil {
		return nil, err
	}
	options := make([]Option, 0, len(records))
	for _, record := range records {
		options = append(options, Option{Value: res.idOf(record), Label: res.title(record)})
	}
	slices.SortFunc(options, func(left, right Option) int {
		return strings.Compare(left.Label, right.Label)
	})

	return options, nil
}

func (res Resource[M, U]) relatedValues(ctx context.Context, records []M, view string) (map[string]map[int64]any, error) {
	columns := columnsOf[M]()
	resolved := map[string]map[int64]any{}
	for _, field := range res.Fields {
		if field.related == "" || !field.visibleIn(view) {
			continue
		}
		ids := make([]int64, 0, len(records))
		for _, record := range records {
			ids = append(ids, reflect.ValueOf(record).FieldByIndex(columns[field.attribute]).Int())
		}
		target, base, err := relatedResource(ctx, field.related)
		if err != nil {
			return nil, err
		}
		titles, viewable, err := target.related(ctx, ids)
		if err != nil {
			return nil, err
		}
		values := make(map[int64]any, len(ids))
		for _, id := range ids {
			values[id] = relatedValue(id, titles, viewable, fmt.Sprintf("%s/%d", base, id))
		}
		resolved[field.attribute] = values
	}

	return resolved, nil
}

func relationAllows(ctx context.Context, field Field, value any) (bool, error) {
	id, ok := value.(int64)
	if !ok {
		return false, nil
	}
	target, _, err := relatedResource(ctx, field.related)
	if err != nil {
		return false, err
	}

	return target.inScope(ctx, id)
}

func relationOptions(ctx context.Context, field Field) ([]map[string]any, error) {
	target, _, err := relatedResource(ctx, field.related)
	if err != nil {
		return nil, err
	}
	options, err := target.relationOptions(ctx)
	if err != nil {
		return nil, err
	}

	return optionMaps(options), nil
}
