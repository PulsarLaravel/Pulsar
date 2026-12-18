package panel

import (
	"context"
	"fmt"
	"maps"
	"net/http"
	"net/url"
	"reflect"
	"slices"
	"strconv"
	"strings"
	"time"

	"go.laravel.com/auth"
	"go.laravel.com/date"
	"go.laravel.com/db"
	"go.laravel.com/inertia"
	"go.laravel.com/model"
	"go.laravel.com/numeric"
	"go.laravel.com/pagination"
	"go.laravel.com/web"
)

const indexPerPage = 25

const relationPerPage = 10

const timestampLayout = "2006-01-02T15:04:05Z"

func (p *Panel) index(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	props, err := definition.index(r.Context(), r.URL.Query().Get("search"), r.Page(indexPerPage), r.URL.Query())
	if err != nil {
		return web.Fail(err)
	}
	if p.resourceLive(definition) {
		markLive(props, resourceChannel(definition.ResourceKey()), "rows", "pagination")
	}
	props["breadcrumbs"] = []map[string]any{currentCrumb(definition.ResourceLabel())}

	return p.Render(r, "Panel/ResourceIndex", props)
}

func (p *Panel) recordPage(r *web.Request) *web.Response {
	if r.PathValue("id") == "lenses" {
		return p.lens(r)
	}
	if r.PathValue("id") == "export" {
		return p.export(r)
	}
	if r.PathValue("page") == "edit" {
		return p.editForm(r)
	}

	return web.Abort(http.StatusNotFound)
}

func (p *Panel) lens(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	props, found, err := definition.lens(r.Context(), r.PathValue("page"), r.URL.Query().Get("search"), r.Page(indexPerPage), r.URL.Query())
	if err != nil {
		return web.Fail(err)
	}
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	if p.resourceLive(definition) {
		markLive(props, resourceChannel(definition.ResourceKey()), "rows", "pagination")
	}
	root, err := p.indexCrumb(r.Context(), definition)
	if err != nil {
		return web.Fail(err)
	}
	lens, _ := props["lens"].(map[string]any)
	label, _ := lens["label"].(string)
	props["breadcrumbs"] = []map[string]any{root, currentCrumb(label)}

	return p.Render(r, "Panel/Lens", props)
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
	props, crumb, err := definition.show(r.Context(), id, func(attribute string) relationQuery {
		query := r.URL.Query()

		return relationQuery{
			search:    query.Get(attribute + "_search"),
			page:      r.PageNamed(attribute+"_page", relationPerPage),
			sort:      query.Get(attribute + "_sort"),
			direction: query.Get(attribute + "_direction"),
		}
	})
	if err != nil {
		return web.Fail(err)
	}
	props["breadcrumbs"], err = p.detailCrumbs(r.Context(), definition, id, crumb)
	if err != nil {
		return web.Fail(err)
	}
	if p.resourceLive(definition) {
		markLive(props, resourceChannel(definition.ResourceKey()), "record")
	}
	if p.liveOn() {
		p.markRelationsLive(definition, props)
	}

	return p.Render(r, "Panel/ResourceDetail", props)
}

func (p *Panel) createForm(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	via := viaOf(r)
	props, _, err := definition.form(r.Context(), p.options.Path, nil, via)
	if err != nil {
		return web.Fail(err)
	}
	props["breadcrumbs"], err = p.createCrumbs(r.Context(), definition, via)
	if err != nil {
		return web.Fail(err)
	}

	return p.Render(r, "Panel/ResourceForm", props)
}

func (p *Panel) editForm(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	id, err := strconv.ParseInt(r.PathValue("id"), 10, 64)
	if err != nil {
		return web.Abort(http.StatusNotFound)
	}
	props, crumb, err := definition.form(r.Context(), p.options.Path, &id, viaParent{})
	if err != nil {
		return web.Fail(err)
	}
	props["breadcrumbs"], err = p.editCrumbs(r.Context(), definition, id, crumb)
	if err != nil {
		return web.Fail(err)
	}

	return p.Render(r, "Panel/ResourceForm", props)
}

func (p *Panel) store(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	values, err := r.JSON[map[string]any]()
	if err != nil {
		return web.Fail(err)
	}
	id, err := definition.store(r.Context(), values)
	if err != nil {
		return web.Fail(err)
	}
	inertia.Flash(r, "toast", "Created.")
	if target, accepted := p.returnPath(r.URL.Query().Get("return")); accepted {
		return web.Redirect(target)
	}

	return web.Redirect(p.resourceURL(r.PathValue("key"), id))
}

func (p *Panel) update(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	id, err := strconv.ParseInt(r.PathValue("id"), 10, 64)
	if err != nil {
		return web.Abort(http.StatusNotFound)
	}
	values, err := r.JSON[map[string]any]()
	if err != nil {
		return web.Fail(err)
	}
	if err := definition.replace(r.Context(), id, values); err != nil {
		return web.Fail(err)
	}
	inertia.Flash(r, "toast", "Saved.")

	return web.Redirect(p.resourceURL(r.PathValue("key"), id))
}

func (p *Panel) destroy(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	id, err := strconv.ParseInt(r.PathValue("id"), 10, 64)
	if err != nil {
		return web.Abort(http.StatusNotFound)
	}
	if err := definition.remove(r.Context(), id); err != nil {
		return web.Fail(err)
	}
	inertia.Flash(r, "toast", "Deleted.")

	return web.Redirect(p.options.Path + "/resources/" + r.PathValue("key"))
}

func (p *Panel) runAction(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	body, err := r.JSON[map[string]any]()
	if err != nil {
		return web.Fail(err)
	}
	outcome, found, err := definition.runAction(r.Context(), r.PathValue("action"), body)
	if err != nil {
		return web.Fail(err)
	}
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	inertia.Flash(r, "toast", outcome.toast)

	return web.Back()
}

func viaOf(r *web.Request) viaParent {
	query := r.URL.Query()
	id, err := strconv.ParseInt(query.Get("via_id"), 10, 64)
	if err != nil {
		return viaParent{}
	}

	return viaParent{key: query.Get("via"), id: id}
}

func (p *Panel) resourceURL(key string, id int64) string {
	return fmt.Sprintf("%s/resources/%s/%d", p.options.Path, key, id)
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

func (res Resource[M, U]) index(ctx context.Context, search string, page pagination.Page, params url.Values) (map[string]any, error) {
	return res.list(ctx, search, page, params, nil)
}

func (res Resource[M, U]) list(ctx context.Context, search string, page pagination.Page, params url.Values, lens *Lens[M, U]) (map[string]any, error) {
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
	view := res
	if lens != nil {
		query, err = narrowed(query, func(group *model.Builder[M]) (*model.Builder[M], error) {
			return lens.Query(ctx, auth.User[U](ctx), group)
		})
		if err != nil {
			return nil, err
		}
		if lens.Fields != nil {
			view.Fields = lens.Fields
		}
	}
	query, filters, err := res.filtered(ctx, query, params)
	if err != nil {
		return nil, err
	}
	defaults := res.OrderBy
	if lens != nil && len(lens.OrderBy) > 0 {
		defaults = lens.OrderBy
	}
	sort := sortOf(view.Fields, params.Get("sort"), params.Get("direction"), defaults)
	paginator, err := sorted(res.searched(query, search), sort).Paginate(ctx, page)
	if err != nil {
		return nil, err
	}

	rows, err := view.rows(ctx, paginator.Items())
	if err != nil {
		return nil, err
	}

	fields, err := view.describe(ctx, "index")
	if err != nil {
		return nil, err
	}
	resource, err := res.describeResource(ctx)
	if err != nil {
		return nil, err
	}
	actions, err := res.describeActions(ctx)
	if err != nil {
		return nil, err
	}
	var exported, imported any
	if lens == nil {
		exported = exportURL(ctx, res.Key)
		imported = importURL(ctx, res.Key, resource["can_create"] == true)
	}

	return map[string]any{
		"resource":   resource,
		"fields":     fields,
		"rows":       rows,
		"pagination": map[string]any{"page": paginator.CurrentPage(), "per_page": paginator.PerPage(), "total": paginator.Total(), "last_page": paginator.LastPage()},
		"search":     search,
		"sort":       sort.prop(view.Fields, res.Fields),
		"filters":    filters,
		"lenses":     res.lensLinks(ctx),
		"actions":    actions,
		"export_url": exported,
		"import_url": imported,
	}, nil
}

func (res Resource[M, U]) rows(ctx context.Context, records []M) ([]map[string]any, error) {
	related, err := res.relatedValues(ctx, records, "index")
	if err != nil {
		return nil, err
	}
	rows := make([]map[string]any, 0, len(records))
	for _, record := range records {
		row, err := res.row(ctx, record, related)
		if err != nil {
			return nil, err
		}
		rows = append(rows, row)
	}

	return rows, nil
}

func (res Resource[M, U]) show(ctx context.Context, id int64, params relationParams) (map[string]any, recordCrumb, error) {
	if err := res.Validate(); err != nil {
		return nil, recordCrumb{}, err
	}
	as := auth.User[U](ctx)
	record, err := res.find(ctx, as, id)
	if err != nil {
		return nil, recordCrumb{}, err
	}
	if err := res.authorize(ctx, as, res.Policy.View, &record); err != nil {
		return nil, recordCrumb{}, err
	}

	fields, err := res.describe(ctx, "detail")
	if err != nil {
		return nil, recordCrumb{}, err
	}
	resource, err := res.describeResource(ctx)
	if err != nil {
		return nil, recordCrumb{}, err
	}
	update, err := res.allows(ctx, res.Policy.Update, &record)
	if err != nil {
		return nil, recordCrumb{}, err
	}
	deletable, err := res.allows(ctx, res.Policy.Delete, &record)
	if err != nil {
		return nil, recordCrumb{}, err
	}
	related, err := res.relatedValues(ctx, []M{record}, "detail")
	if err != nil {
		return nil, recordCrumb{}, err
	}
	relations, hidden, err := res.relationProps(ctx, id, params)
	if err != nil {
		return nil, recordCrumb{}, err
	}
	fields = slices.DeleteFunc(fields, func(descriptor map[string]any) bool {
		return hidden[descriptor["attribute"].(string)]
	})

	actions, err := res.describeActions(ctx)
	if err != nil {
		return nil, recordCrumb{}, err
	}
	runnable, err := res.runnableActions(ctx, record, true)
	if err != nil {
		return nil, recordCrumb{}, err
	}

	values := res.values(record, "detail", related)
	if err := res.loadChecklists(ctx, record, "detail", values); err != nil {
		return nil, recordCrumb{}, err
	}
	if err := res.renderMarkdown(ctx, values); err != nil {
		return nil, recordCrumb{}, err
	}

	props := map[string]any{
		"resource": resource,
		"fields":   fields,
		"actions":  actions,
		"record": map[string]any{
			"id":     res.idOf(record),
			"title":  res.title(record),
			"values": values,
			"can":    map[string]any{"update": update, "delete": deletable, "actions": runnable},
		},
	}
	maps.Copy(props, relations)

	return props, res.crumbOf(record), nil
}

func (res Resource[M, U]) form(ctx context.Context, path string, id *int64, via viaParent) (map[string]any, recordCrumb, error) {
	if err := res.Validate(); err != nil {
		return nil, recordCrumb{}, err
	}
	as := auth.User[U](ctx)
	fields, err := res.describe(ctx, "form")
	if err != nil {
		return nil, recordCrumb{}, err
	}
	resource, err := res.describeResource(ctx)
	if err != nil {
		return nil, recordCrumb{}, err
	}

	if id == nil {
		if err := authorizeAbility(ctx, res.Policy.Create); err != nil {
			return nil, recordCrumb{}, err
		}
		values := map[string]any{}
		for _, field := range res.Fields {
			if field.visibleIn("form") {
				values[field.attribute] = nil
			}
			if field.listed() && field.visibleIn("form") {
				values[field.attribute] = []any{}
			}
		}
		if err := res.lockVia(ctx, via, fields, values); err != nil {
			return nil, recordCrumb{}, err
		}

		return map[string]any{
			"resource": resource,
			"mode":     "create",
			"fields":   fields,
			"values":   values,
			"action":   map[string]any{"method": "post", "url": formURL(path, res.Key, nil)},
		}, recordCrumb{}, nil
	}

	record, err := res.find(ctx, as, *id)
	if err != nil {
		return nil, recordCrumb{}, err
	}
	if err := res.authorize(ctx, as, res.Policy.Update, &record); err != nil {
		return nil, recordCrumb{}, err
	}

	values := res.values(record, "form", nil)
	if err := res.loadChecklists(ctx, record, "form", values); err != nil {
		return nil, recordCrumb{}, err
	}

	return map[string]any{
		"resource": resource,
		"mode":     "edit",
		"fields":   fields,
		"values":   values,
		"action":   map[string]any{"method": "put", "url": formURL(path, res.Key, id)},
	}, res.crumbOf(record), nil
}

func (res Resource[M, U]) store(ctx context.Context, values map[string]any) (int64, error) {
	return res.Store(ctx, auth.User[U](ctx), values)
}

func (res Resource[M, U]) replace(ctx context.Context, id int64, values map[string]any) error {
	return res.Update(ctx, auth.User[U](ctx), id, values)
}

func (res Resource[M, U]) remove(ctx context.Context, id int64) error {
	return res.Delete(ctx, auth.User[U](ctx), id)
}

func formURL(path, key string, id *int64) string {
	base := path + "/resources/" + key
	if id == nil {
		return base
	}

	return fmt.Sprintf("%s/%d", base, *id)
}

func (res Resource[M, U]) scoped(ctx context.Context) (*model.Builder[M], error) {
	query := model.Query[M]()
	if res.Scope == nil {
		return query, nil
	}

	return res.Scope(ctx, auth.User[U](ctx), query)
}

// searched keeps rows whose searchable columns contain the search. The raw
// condition names each column with its table, quoted for the dialect of the
// connection the query runs on, so a joined table sharing a column name, a
// table named with a reserved word, and a Scope that moves the query to
// another connection with On all work.
//
// The model builder keeps the connection from On to itself and has no
// deferred condition, so the condition is a correlated EXISTS on the model's
// own table, aliased, whose LIKE group is built with db.Query.WhereGroupOn:
// the query compiles it with the connection it runs on. The subquery matches
// the outer row by id, so the database looks each row up by its primary key
// and the outer query's scope, foreign key and lens still narrow the rows.
func (res Resource[M, U]) searched(query *model.Builder[M], search string) *model.Builder[M] {
	terms := res.searchableAttributes()
	if search == "" || len(terms) == 0 {
		return query
	}
	pattern := "%" + escapeLike(search) + "%"
	table := tableOf[M]()
	matching := db.Table(table+" as "+searchAlias).
		SelectRaw("1").
		WhereColumn(searchAlias+".id", "=", table+".id").
		WhereGroupOn(func(conn *db.DB, group *db.Query) *db.Query {
			for index, attribute := range terms {
				condition := likeCondition(conn.Dialect().Quote(searchAlias + "." + attribute))
				if index == 0 {
					group = group.WhereRaw(condition, pattern)
					continue
				}
				group = group.OrWhereRaw(condition, pattern)
			}

			return group
		})

	return query.WhereExists(matching)
}

// searchAlias names the model's table inside the search's EXISTS subquery, so
// its columns stay apart from the outer query's.
const searchAlias = "pulsar_search"

func (res Resource[M, U]) searchableAttributes() []string {
	var attributes []string
	for _, field := range res.Fields {
		if field.searchable {
			attributes = append(attributes, field.attribute)
		}
	}

	return attributes
}

// tableOf names M's table as the model package does: its TableName method,
// else the table named after the type, or after the related model a join-row
// element embeds (struct { Role; Join Membership `model:"join"` }).
func tableOf[M any]() string {
	if named, ok := any(new(M)).(interface{ TableName() string }); ok {
		return named.TableName()
	}
	model := reflect.TypeFor[M]()
	if related, ok := joinRowElement(model); ok {
		return db.TableName(related.Name())
	}

	return db.TableName(model.Name())
}

// joinRowElement returns the related model a join-row element embeds: a struct
// of two fields, the embedded model and a struct tagged model:"join".
func joinRowElement(t reflect.Type) (reflect.Type, bool) {
	if t.Kind() != reflect.Struct || t.NumField() != 2 {
		return nil, false
	}
	var embedded, join reflect.Type
	for field := range t.Fields() {
		switch {
		case field.Tag.Get("model") == "join" && field.Type.Kind() == reflect.Struct:
			join = field.Type
		case field.Anonymous && field.Type.Kind() == reflect.Struct && field.IsExported():
			embedded = field.Type
		}
	}

	return embedded, embedded != nil && join != nil
}

// likeEscape escapes LIKE wildcards in a search. It is "!", not a backslash:
// MySQL and MariaDB read a backslash in the SQL literal ESCAPE '\' as
// escaping the closing quote, while every database accepts ESCAPE '!'.
const likeEscape = "!"

// likeCondition matches a quoted column against an escaped pattern, ignoring case.
func likeCondition(column string) string {
	return "LOWER(" + column + ") LIKE LOWER(?) ESCAPE '" + likeEscape + "'"
}

func escapeLike(term string) string {
	return strings.NewReplacer(likeEscape, likeEscape+likeEscape, "%", likeEscape+"%", "_", likeEscape+"_").Replace(term)
}

func (res Resource[M, U]) row(ctx context.Context, record M, related map[string]map[int64]any) (map[string]any, error) {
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

	actions, err := res.runnableActions(ctx, record, view)
	if err != nil {
		return nil, err
	}

	values := res.values(record, "index", related)
	if err := res.loadChecklists(ctx, record, "index", values); err != nil {
		return nil, err
	}

	return map[string]any{
		"id":     res.idOf(record),
		"values": values,
		"can":    map[string]any{"view": view, "update": update, "delete": deletable, "actions": actions},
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
		if field.morphTo() {
			types, err := morphTypeOptions(ctx, field)
			if err != nil {
				return nil, err
			}
			descriptor["types"] = types
		}
		if field.isMedia() {
			descriptor["upload_url"] = panelPath(ctx) + "/uploads/" + res.Key + "/" + field.attribute
		}
		if field.belongsTo() && view == "form" {
			options, err := relationOptions(ctx, field)
			if err != nil {
				return nil, err
			}
			descriptor["options"] = options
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

func (res Resource[M, U]) values(record M, view string, related map[string]map[int64]any) map[string]any {
	columns := columnsOf[M]()
	values := reflect.ValueOf(record)
	encoded := map[string]any{}
	for _, field := range res.Fields {
		if field.morphTo() && field.visibleIn(view) {
			encoded[field.attribute] = res.morphValueOf(field, values, related)
			continue
		}
		if field.computed != nil && field.visibleIn(view) {
			encoded[field.attribute] = encodeValue(field.computed(record))
			continue
		}
		if !field.visibleIn(view) || !field.isColumn() {
			continue
		}
		value := values.FieldByIndex(columns[field.attribute]).Interface()
		if resolved, ok := related[field.attribute]; ok {
			encoded[field.attribute] = nil
			if id, present := foreignKey(reflect.ValueOf(value)); present {
				encoded[field.attribute] = resolved[id]
			}
			continue
		}
		encoded[field.attribute] = encodeValue(value)
	}

	return encoded
}

func (res Resource[M, U]) idOf(record M) int64 {
	return reflect.ValueOf(record).FieldByIndex(columnsOf[M]()["id"]).Int()
}

func encodeValue(value any) any {
	switch typed := value.(type) {
	case numeric.Decimal:
		return typed.String()
	case date.Date:
		return typed.String()
	case *date.Date:
		if typed == nil {
			return nil
		}

		return typed.String()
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

func renderTranslations(ctx context.Context, render func(ctx context.Context, source string) (string, error), translations map[string]any) error {
	for locale, source := range translations {
		text, _ := source.(string)
		if text == "" {
			continue
		}
		html, err := render(ctx, text)
		if err != nil {
			return err
		}
		translations[locale] = html
	}

	return nil
}

func (res Resource[M, U]) renderMarkdown(ctx context.Context, values map[string]any) error {
	render := markdownRenderer(ctx)
	if render == nil {
		return nil
	}
	for _, field := range res.Fields {
		if translations, ok := values[field.attribute].(map[string]any); ok && field.markdown() {
			if err := renderTranslations(ctx, render, translations); err != nil {
				return err
			}
			continue
		}
		source, ok := values[field.attribute].(string)
		if !field.markdown() || !ok || source == "" {
			continue
		}
		html, err := render(ctx, source)
		if err != nil {
			return err
		}
		values[field.attribute] = html
	}

	return nil
}
