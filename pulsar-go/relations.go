package panel

import (
	"context"
	"fmt"
	"reflect"
	"slices"
	"strings"

	laravel "go.laravel.com"
	"go.laravel.com/inertia"
	"go.laravel.com/pagination"
)

func BelongsTo(label, attribute, resourceKey string) Field {
	return Field{component: "belongs_to", label: label, attribute: attribute, related: resourceKey}
}

func HasMany(label, attribute, resourceKey, foreignKey string) Field {
	return Field{
		component:  "has_many",
		label:      label,
		attribute:  attribute,
		related:    resourceKey,
		foreignKey: foreignKey,
		hideIndex:  true,
		hideForm:   true,
	}
}

func (f Field) belongsTo() bool {
	return f.component == "belongs_to"
}

func (f Field) hasMany() bool {
	return f.component == "has_many"
}

func (f Field) isColumn() bool {
	return !f.hasMany() && !f.morphMany() && !f.morphTo() && !f.listed() && f.computed == nil
}

type relationLink struct {
	column     string
	typeColumn string
	typeValue  string
	hide       string
	via        string
}

type relationQuery struct {
	search    string
	page      pagination.Page
	sort      string
	direction string
}

type relationParams func(attribute string) relationQuery

type viaParent struct {
	key string
	id  int64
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
		if err := validateParents(definition, byKey); err != nil {
			return err
		}
		for _, field := range definition.fieldList() {
			if field.morphTo() {
				if err := validateMorphTypes(definition, field, byKey); err != nil {
					return err
				}
				continue
			}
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
			if field.hasMany() && !pointsBack(target, field.foreignKey, definition.ResourceKey()) {
				return fmt.Errorf("panel: field %q on %q needs a BelongsTo on %q.%q pointing back at %q", field.attribute, definition.ResourceKey(), field.related, field.foreignKey, definition.ResourceKey())
			}
			if _, lists := target.morphValue(field.morphName, definition.ResourceKey()); field.morphMany() && !lists {
				return fmt.Errorf("panel: field %q on %q needs a MorphTo %q on %q that lists %q", field.attribute, definition.ResourceKey(), field.morphName, field.related, definition.ResourceKey())
			}
		}
	}

	return nil
}

func validateParents(definition ResourceDefinition, byKey map[string]ResourceDefinition) error {
	parents := []string{}
	for _, field := range definition.fieldList() {
		if field.parent {
			parents = append(parents, field.attribute)
		}
	}
	if len(parents) > 1 {
		return fmt.Errorf("panel: %q has two parent fields, %q and %q", definition.ResourceKey(), parents[0], parents[1])
	}
	seen := map[string]bool{definition.ResourceKey(): true}
	current := definition
	for {
		field, found := current.parentField()
		if !found {
			return nil
		}
		if seen[field.related] {
			return fmt.Errorf("panel: the parent fields of %q loop back to it", definition.ResourceKey())
		}
		next, known := byKey[field.related]
		if !known {
			return nil
		}
		seen[field.related] = true
		current = next
	}
}

func pointsBack(target ResourceDefinition, foreignKey, parentKey string) bool {
	for _, field := range target.fieldList() {
		if field.belongsTo() && field.attribute == foreignKey && field.related == parentKey {
			return true
		}
	}

	return false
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
		if field.morphTo() && field.visibleIn(view) {
			if err := res.morphValues(ctx, field, records, resolved); err != nil {
				return nil, err
			}
			continue
		}
		if !field.belongsTo() || !field.visibleIn(view) {
			continue
		}
		ids := make([]int64, 0, len(records))
		for _, record := range records {
			id, present := foreignKey(reflect.ValueOf(record).FieldByIndex(columns[field.attribute]))
			if present {
				ids = append(ids, id)
			}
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

func (res Resource[M, U]) relationIndex(ctx context.Context, link relationLink, parentID int64, params relationQuery) (map[string]any, error) {
	query, err := res.scoped(ctx)
	if err != nil {
		return nil, err
	}
	query = query.WhereEq(link.column, parentID)
	if link.typeColumn != "" {
		query = query.WhereEq(link.typeColumn, link.typeValue)
	}
	shown := slices.DeleteFunc(slices.Clone(res.Fields), func(field Field) bool {
		return field.attribute == link.hide
	})
	// Every row holds the parent's id in the hidden link column, and a morph
	// card's rows all share one type and id, so ordering by any of them does nothing: the
	// card skips them for the next default column.
	defaults := slices.DeleteFunc(slices.Clone(res.OrderBy), func(order Order) bool {
		return order.column == link.hide || order.column == link.column || (link.typeColumn != "" && order.column == link.typeColumn)
	})
	sort := sortOf(shown, params.sort, params.direction, defaults)
	paginator, err := sorted(res.searched(query, params.search), sort).Paginate(ctx, params.page)
	if err != nil {
		return nil, err
	}
	rows, err := res.rows(ctx, paginator.Items())
	if err != nil {
		return nil, err
	}
	for _, row := range rows {
		delete(row["values"].(map[string]any), link.hide)
	}
	fields, err := res.describe(ctx, "index")
	if err != nil {
		return nil, err
	}
	fields = slices.DeleteFunc(fields, func(descriptor map[string]any) bool {
		return descriptor["attribute"] == link.hide
	})
	resource, err := res.describeResource(ctx)
	if err != nil {
		return nil, err
	}
	var createHref any
	if link.via != "" && resource["can_create"] == true {
		createHref = fmt.Sprintf("%s/resources/%s/new?via=%s&via_id=%d", installed(ctx).options.Path, res.Key, link.via, parentID)
	}

	return map[string]any{
		"resource":    resource,
		"fields":      fields,
		"rows":        rows,
		"pagination":  map[string]any{"page": paginator.CurrentPage(), "per_page": paginator.PerPage(), "total": paginator.Total(), "last_page": paginator.LastPage()},
		"search":      params.search,
		"sort":        sort.prop(res.Fields),
		"create_href": createHref,
	}, nil
}

func (res Resource[M, U]) relationProps(ctx context.Context, id int64, params relationParams) (map[string]any, map[string]bool, error) {
	props := map[string]any{}
	hidden := map[string]bool{}
	for _, field := range res.Fields {
		if !field.hasMany() && !field.morphMany() {
			continue
		}
		target, _, err := relatedResource(ctx, field.related)
		if err != nil {
			return nil, nil, err
		}
		link := relationLink{column: field.foreignKey, hide: field.foreignKey, via: res.Key}
		if field.morphMany() {
			value, _ := target.morphValue(field.morphName, res.Key)
			link = relationLink{column: field.morphName + "_id", typeColumn: field.morphName + "_type", typeValue: value, hide: field.morphName}
		}
		listed, err := target.listed(ctx)
		if err != nil {
			return nil, nil, err
		}
		if !listed {
			hidden[field.attribute] = true
			continue
		}
		query := params(field.attribute)
		load := func(ctx context.Context) (map[string]any, error) {
			return target.relationIndex(ctx, link, id, query)
		}
		if field.collapsed || field.tab != "" {
			props["relations."+field.attribute] = inertia.Optional(load)
			continue
		}
		props["relations."+field.attribute] = inertia.Defer(load)
	}

	return props, hidden, nil
}

func (res Resource[M, U]) lockVia(ctx context.Context, via viaParent, fields []map[string]any, values map[string]any) error {
	if via.key == "" {
		return nil
	}
	for _, field := range res.Fields {
		if !field.belongsTo() || field.related != via.key || !field.visibleIn("form") {
			continue
		}
		allowed, err := relationAllows(ctx, field, via.id)
		if err != nil {
			return err
		}
		if !allowed {
			continue
		}
		values[field.attribute] = via.id
		for _, descriptor := range fields {
			if descriptor["attribute"] == field.attribute {
				descriptor["locked"] = true
			}
		}
	}

	return nil
}

func foreignKey(value reflect.Value) (int64, bool) {
	if value.Kind() != reflect.Pointer {
		return value.Int(), true
	}
	if value.IsNil() {
		return 0, false
	}

	return value.Elem().Int(), true
}
