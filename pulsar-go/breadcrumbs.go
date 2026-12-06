package panel

import (
	"context"
	"reflect"
	"strings"

	"go.laravel.com/auth"
)

const breadcrumbDepth = 5

func linkedCrumb(label, href string) map[string]any {
	return map[string]any{"label": label, "href": href}
}

func currentCrumb(label string) map[string]any {
	return map[string]any{"label": label, "href": nil}
}

func (res Resource[M, U]) parentField() (Field, bool) {
	for _, field := range res.Fields {
		if field.parent {
			return field, true
		}
	}

	return Field{}, false
}

func (res Resource[M, U]) parentID(ctx context.Context, id int64) (int64, bool, error) {
	field, found := res.parentField()
	if !found {
		return 0, false, nil
	}
	record, err := res.find(ctx, auth.User[U](ctx), id)
	if err != nil {
		return 0, false, nil
	}
	parent, present := foreignKey(reflect.ValueOf(record).FieldByIndex(columnsOf[M]()[field.attribute]))

	return parent, present, nil
}

func (p *Panel) definitionNamed(key string) (ResourceDefinition, bool) {
	for _, definition := range p.options.Resources {
		if definition.ResourceKey() == key {
			return definition, true
		}
	}

	return nil, false
}

func (p *Panel) indexCrumb(ctx context.Context, definition ResourceDefinition) (map[string]any, error) {
	listed, err := definition.listed(ctx)
	if err != nil {
		return nil, err
	}
	if !listed {
		return currentCrumb(definition.ResourceLabel()), nil
	}

	return linkedCrumb(definition.ResourceLabel(), p.options.Path+"/resources/"+definition.ResourceKey()), nil
}

func (p *Panel) recordTrail(ctx context.Context, definition ResourceDefinition, id int64, title string) ([]map[string]any, error) {
	trail := []map[string]any{linkedCrumb(title, p.resourceURL(definition.ResourceKey(), id))}
	top := definition
	for range breadcrumbDepth {
		field, found := top.parentField()
		if !found {
			break
		}
		parentID, present, err := top.parentID(ctx, id)
		if err != nil {
			return nil, err
		}
		if !present {
			break
		}
		parent, found := p.definitionNamed(field.related)
		if !found {
			break
		}
		parentTitle, visible, err := parent.recordTitle(ctx, parentID)
		if err != nil {
			return nil, err
		}
		if !visible {
			break
		}
		trail = append([]map[string]any{linkedCrumb(parentTitle, p.resourceURL(parent.ResourceKey(), parentID))}, trail...)
		top, id = parent, parentID
	}
	root, err := p.indexCrumb(ctx, top)
	if err != nil {
		return nil, err
	}

	return append([]map[string]any{root}, trail...), nil
}

func (p *Panel) detailCrumbs(ctx context.Context, definition ResourceDefinition, id int64, title string) ([]map[string]any, error) {
	trail, err := p.recordTrail(ctx, definition, id, title)
	if err != nil {
		return nil, err
	}
	trail[len(trail)-1] = currentCrumb(title)

	return trail, nil
}

func (p *Panel) editCrumbs(ctx context.Context, definition ResourceDefinition, id int64) ([]map[string]any, error) {
	title, _, err := definition.recordTitle(ctx, id)
	if err != nil {
		return nil, err
	}
	trail, err := p.recordTrail(ctx, definition, id, title)
	if err != nil {
		return nil, err
	}

	return append(trail, currentCrumb("Edit")), nil
}

func (p *Panel) createCrumbs(ctx context.Context, definition ResourceDefinition, via viaParent) ([]map[string]any, error) {
	label := currentCrumb("New " + strings.ToLower(definition.singularLabel()))
	parent, found := p.definitionNamed(via.key)
	if found {
		title, visible, err := parent.recordTitle(ctx, via.id)
		if err != nil {
			return nil, err
		}
		if visible {
			trail, err := p.recordTrail(ctx, parent, via.id, title)
			if err != nil {
				return nil, err
			}

			return append(trail, label), nil
		}
	}
	root, err := p.indexCrumb(ctx, definition)
	if err != nil {
		return nil, err
	}

	return []map[string]any{root, label}, nil
}

func (p *Panel) returnPath(raw string) (string, bool) {
	if !strings.HasPrefix(raw, p.options.Path+"/") {
		return "", false
	}
	if strings.Contains(raw, "//") || strings.Contains(raw, ":") || strings.Contains(raw, `\`) {
		return "", false
	}

	return raw, true
}
