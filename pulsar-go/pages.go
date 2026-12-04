package panel

import (
	"context"
	"net/http"
	"reflect"
	"strconv"
	"strings"
	"time"

	"go.laravel.com/auth"
	"go.laravel.com/model"
	"go.laravel.com/pagination"
	"go.laravel.com/web"
)

const indexPerPage = 25

const timestampLayout = "2006-01-02T15:04:05Z"

func (p *Panel) index(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	props, err := definition.index(r.Context(), r.URL.Query().Get("search"), r.Page(indexPerPage))
	if err != nil {
		return web.Fail(err)
	}

	return p.Render(r, "Panel/ResourceIndex", props)
}

func (p *Panel) show(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	id, err := strconv.ParseInt(r.PathValue("id"), 10, 64)
	if err != nil {
		return web.Abort(http.StatusNotFound)
	}
	props, err := definition.show(r.Context(), id)
	if err != nil {
		return web.Fail(err)
	}

	return p.Render(r, "Panel/ResourceDetail", props)
}

func (p *Panel) resource(r *web.Request) (ResourceDefinition, bool) {
	key := r.PathValue("key")
	for _, definition := range p.options.Resources {
		if definition.ResourceKey() == key {
			return definition, true
		}
	}

	return nil, false
}

func (res Resource[M, U]) index(ctx context.Context, search string, page pagination.Page) (map[string]any, error) {
	if err := res.Validate(); err != nil {
		return nil, err
	}
	if err := authorizeAbility(ctx, res.Policy.ViewAny); err != nil {
		return nil, err
	}

	query, err := res.scoped(ctx)
	if err != nil {
		return nil, err
	}
	paginator, err := res.searched(query, search).OrderByDesc("id").Paginate(ctx, page)
	if err != nil {
		return nil, err
	}

	rows := make([]map[string]any, 0, len(paginator.Items()))
	for _, record := range paginator.Items() {
		row, err := res.row(ctx, record)
		if err != nil {
			return nil, err
		}
		rows = append(rows, row)
	}

	fields, err := res.describe(ctx, "index")
	if err != nil {
		return nil, err
	}
	resource, err := res.describeResource(ctx)
	if err != nil {
		return nil, err
	}

	return map[string]any{
		"resource":   resource,
		"fields":     fields,
		"rows":       rows,
		"pagination": map[string]any{"page": paginator.CurrentPage(), "per_page": paginator.PerPage(), "total": paginator.Total(), "last_page": paginator.LastPage()},
		"search":     search,
	}, nil
}

func (res Resource[M, U]) show(ctx context.Context, id int64) (map[string]any, error) {
	if err := res.Validate(); err != nil {
		return nil, err
	}
	as := auth.User[U](ctx)
	record, err := res.find(ctx, as, id)
	if err != nil {
		return nil, err
	}
	if err := res.authorize(ctx, as, res.Policy.View, &record); err != nil {
		return nil, err
	}

	fields, err := res.describe(ctx, "detail")
	if err != nil {
		return nil, err
	}
	resource, err := res.describeResource(ctx)
	if err != nil {
		return nil, err
	}
	update, err := res.allows(ctx, res.Policy.Update, &record)
	if err != nil {
		return nil, err
	}
	deletable, err := res.allows(ctx, res.Policy.Delete, &record)
	if err != nil {
		return nil, err
	}

	return map[string]any{
		"resource": resource,
		"fields":   fields,
		"record": map[string]any{
			"id":     res.idOf(record),
			"values": res.values(record, "detail"),
			"can":    map[string]bool{"update": update, "delete": deletable},
		},
	}, nil
}

func (res Resource[M, U]) scoped(ctx context.Context) (*model.Builder[M], error) {
	query := model.Query[M]()
	if res.Scope == nil {
		return query, nil
	}

	return res.Scope(ctx, auth.User[U](ctx), query)
}

func (res Resource[M, U]) searched(query *model.Builder[M], search string) *model.Builder[M] {
	terms := res.searchableAttributes()
	if search == "" || len(terms) == 0 {
		return query
	}
	pattern := "%" + escapeLike(search) + "%"

	return query.WhereGroup(func(group *model.Builder[M]) *model.Builder[M] {
		for index, attribute := range terms {
			condition := "LOWER(" + attribute + ") LIKE LOWER(?) ESCAPE '\\'"
			if index == 0 {
				group = group.WhereRaw(condition, pattern)
				continue
			}
			group = group.OrWhereRaw(condition, pattern)
		}

		return group
	})
}

func (res Resource[M, U]) searchableAttributes() []string {
	var attributes []string
	for _, field := range res.Fields {
		if field.searchable {
			attributes = append(attributes, field.attribute)
		}
	}

	return attributes
}

func escapeLike(term string) string {
	return strings.NewReplacer(`\`, `\\`, `%`, `\%`, `_`, `\_`).Replace(term)
}

func (res Resource[M, U]) row(ctx context.Context, record M) (map[string]any, error) {
	view, err := res.allows(ctx, res.Policy.View, &record)
	if err != nil {
		return nil, err
	}
	update, err := res.allows(ctx, res.Policy.Update, &record)
	if err != nil {
		return nil, err
	}
	deletable, err := res.allows(ctx, res.Policy.Delete, &record)
	if err != nil {
		return nil, err
	}

	return map[string]any{
		"id":     res.idOf(record),
		"values": res.values(record, "index"),
		"can":    map[string]bool{"view": view, "update": update, "delete": deletable},
	}, nil
}

func (res Resource[M, U]) allows(ctx context.Context, ability func(*M) auth.Ability[U], record *M) (bool, error) {
	if ability == nil {
		return false, nil
	}

	return auth.Can(ctx, ability(record))
}

func (res Resource[M, U]) describe(ctx context.Context, view string) ([]map[string]any, error) {
	descriptors := []map[string]any{}
	for _, field := range res.Fields {
		if !field.visibleIn(view) {
			continue
		}
		descriptor, err := field.Descriptor(ctx)
		if err != nil {
			return nil, err
		}
		descriptors = append(descriptors, descriptor)
	}

	return descriptors, nil
}

func (res Resource[M, U]) describeResource(ctx context.Context) (map[string]any, error) {
	canCreate := false
	if res.Policy.Create != nil {
		allowed, err := auth.Can(ctx, res.Policy.Create)
		if err != nil {
			return nil, err
		}
		canCreate = allowed
	}

	return map[string]any{
		"key":            res.Key,
		"label":          res.Label,
		"singular_label": res.Name,
		"can_create":     canCreate,
	}, nil
}

func authorizeAbility[U any](ctx context.Context, ability auth.Ability[U]) error {
	if ability == nil {
		return auth.Deny("This action is unauthorized.")
	}

	return auth.Authorize(ctx, ability)
}

func (res Resource[M, U]) values(record M, view string) map[string]any {
	columns := columnsOf[M]()
	values := reflect.ValueOf(record)
	encoded := map[string]any{}
	for _, field := range res.Fields {
		if !field.visibleIn(view) {
			continue
		}
		encoded[field.attribute] = encodeValue(values.FieldByIndex(columns[field.attribute]).Interface())
	}

	return encoded
}

func (res Resource[M, U]) idOf(record M) int64 {
	return reflect.ValueOf(record).FieldByIndex(columnsOf[M]()["id"]).Int()
}

func encodeValue(value any) any {
	switch typed := value.(type) {
	case time.Time:
		return typed.UTC().Format(timestampLayout)
	case *time.Time:
		if typed == nil {
			return nil
		}

		return typed.UTC().Format(timestampLayout)
	}

	reflected := reflect.ValueOf(value)
	if reflected.Kind() == reflect.Pointer {
		if reflected.IsNil() {
			return nil
		}

		return reflected.Elem().Interface()
	}

	return value
}
