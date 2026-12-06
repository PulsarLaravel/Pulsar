package panel

import (
	"context"
	"errors"
	"fmt"
	"reflect"
	"strings"

	"go.laravel.com/auth"
	"go.laravel.com/db"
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

type recordCrumb struct {
	title     string
	parent    int64
	hasParent bool
}

func (res Resource[M, U]) crumbOf(record M) recordCrumb {
	crumb := recordCrumb{title: res.title(record)}
	if crumb.title == "" {
		crumb.title = fmt.Sprintf("%s #%v", res.singularLabel(), res.idOf(record))
	}
	field, found := res.parentField()
	if !found {
		return crumb
	}
	crumb.parent, crumb.hasParent = foreignKey(reflect.ValueOf(record).FieldByIndex(columnsOf[M]()[field.attribute]))

	return crumb
}

func (res Resource[M, U]) loadCrumb(ctx context.Context, id int64) (recordCrumb, bool, error) {
	record, err := res.find(ctx, auth.User[U](ctx), id)
	var missing *db.NotFoundError
	if errors.As(err, &missing) {
		return recordCrumb{}, false, nil
	}
	if err != nil {
		return recordCrumb{}, false, err
	}
	visible, err := res.allows(ctx, res.Policy.View, &record)
	if err != nil || !visible {
		return recordCrumb{}, false, err
	}

	return res.crumbOf(record), true, nil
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

func (p *Panel) recordTrail(ctx context.Context, definition ResourceDefinition, id int64, start recordCrumb) ([]map[string]any, error) {
	trail := []map[string]any{linkedCrumb(start.title, p.resourceURL(definition.ResourceKey(), id))}
	top, source := definition, start
	for range breadcrumbDepth {
		if !source.hasParent {
			break
		}
		field, _ := top.parentField()
		parent, found := p.definitionNamed(field.related)
		if !found {
			break
		}
		loaded, visible, err := parent.loadCrumb(ctx, source.parent)
		if err != nil {
			return nil, err
		}
		if !visible {
			break
		}
		trail = append([]map[string]any{linkedCrumb(loaded.title, p.resourceURL(parent.ResourceKey(), source.parent))}, trail...)
		top, source = parent, loaded
	}
	root, err := p.indexCrumb(ctx, top)
	if err != nil {
		return nil, err
	}

	return append([]map[string]any{root}, trail...), nil
}

func (p *Panel) detailCrumbs(ctx context.Context, definition ResourceDefinition, id int64, crumb recordCrumb) ([]map[string]any, error) {
	trail, err := p.recordTrail(ctx, definition, id, crumb)
	if err != nil {
		return nil, err
	}
	trail[len(trail)-1] = currentCrumb(crumb.title)

	return trail, nil
}

func (p *Panel) editCrumbs(ctx context.Context, definition ResourceDefinition, id int64, crumb recordCrumb) ([]map[string]any, error) {
	trail, err := p.recordTrail(ctx, definition, id, crumb)
	if err != nil {
		return nil, err
	}

	return append(trail, currentCrumb("Edit")), nil
}

func (p *Panel) createCrumbs(ctx context.Context, definition ResourceDefinition, via viaParent) ([]map[string]any, error) {
	label := currentCrumb("New " + strings.ToLower(definition.singularLabel()))
	parent, found := p.definitionNamed(via.key)
	if found {
		crumb, visible, err := parent.loadCrumb(ctx, via.id)
		if err != nil {
			return nil, err
		}
		if visible {
			trail, err := p.recordTrail(ctx, parent, via.id, crumb)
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
