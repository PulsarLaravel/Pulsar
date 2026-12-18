package panel

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"reflect"
	"regexp"

	"go.laravel.com/auth"
	"go.laravel.com/date"
	"go.laravel.com/db"
	"go.laravel.com/model"
	"go.laravel.com/numeric"
	"go.laravel.com/validation"
	"go.laravel.com/web"
)

var resourceKey = regexp.MustCompile(`^[a-z][a-z0-9-]*$`)

type Policy[M, U any] struct {
	ViewAny auth.Ability[U]
	Create  auth.Ability[U]
	View    func(record *M) auth.Ability[U]
	Update  func(record *M) auth.Ability[U]
	Delete  func(record *M) auth.Ability[U]
}

type Resource[M, U any] struct {
	Key      string
	Label    string
	Name     string
	Group    string
	Icon     string
	Admin    bool
	Fields   []Field
	Policy   Policy[M, U]
	Scope    func(ctx context.Context, as *U, query *model.Builder[M]) (*model.Builder[M], error)
	Title    func(record M) string
	Filters  []Filter[M, U]
	Lenses   []Lens[M, U]
	OrderBy  []Order
	Actions  []Action[M, U]
	Defaults func(ctx context.Context, as *U) (map[string]any, error)

	HideFromGlobalSearch bool

	static bool
}

func (res Resource[M, U]) title(record M) string {
	if res.Title != nil {
		return res.Title(record)
	}

	return fmt.Sprintf("%s #%d", res.Name, res.idOf(record))
}

func (res Resource[M, U]) ResourceKey() string {
	return res.Key
}

func (res Resource[M, U]) ResourceLabel() string {
	return res.navLabel()
}

func (res Resource[M, U]) ActionList() []ActionInfo {
	list := make([]ActionInfo, 0, len(res.Actions))
	for _, action := range res.Actions {
		list = append(list, ActionInfo{Key: action.Key, Label: action.Label})
	}

	return list
}

func (res Resource[M, U]) navLabel() string {
	return res.Label
}

func (res Resource[M, U]) navGroup() string {
	return res.Group
}

func (res Resource[M, U]) navIcon() string {
	return res.Icon
}

func (res Resource[M, U]) navSection() string {
	if res.Admin {
		return "admin"
	}

	return "resources"
}

func (res Resource[M, U]) listed(ctx context.Context) (bool, error) {
	if res.Policy.ViewAny == nil {
		return false, nil
	}

	return auth.Can(ctx, res.Policy.ViewAny)
}

func (res Resource[M, U]) Validate() error {
	if !resourceKey.MatchString(res.Key) {
		return fmt.Errorf("panel: resource key %q must start with a lowercase letter and use only lowercase letters, digits and dashes", res.Key)
	}

	columns := columnsOf[M]()
	if _, ok := columns["id"]; !ok {
		return fmt.Errorf("panel: %q needs an id column", res.Key)
	}

	for _, field := range res.Fields {
		if missing := missingMorphColumns(field, columns); field.morphTo() && len(missing) > 0 {
			return fmt.Errorf("panel: %s has no column %q", res.Name, missing[0])
		}
		if !field.isColumn() {
			continue
		}
		if _, ok := columns[field.attribute]; !ok {
			return fmt.Errorf("panel: %s has no column %q", res.Name, field.attribute)
		}
		if field.component == "select" && field.options == nil {
			return fmt.Errorf("panel: %s select %q has no options", res.Name, field.attribute)
		}
		if field.translatable() && len(field.locales) == 0 {
			return fmt.Errorf("panel: translatable field %q on %q has no locales", field.attribute, res.Key)
		}
		if field.translatable() && field.searchable {
			return fmt.Errorf("panel: translatable field %q on %q can't be searchable", field.attribute, res.Key)
		}
	}

	for _, order := range res.OrderBy {
		if _, ok := columns[order.column]; !ok {
			return fmt.Errorf("panel: %q orders by %q, which isn't a column", res.Key, order.column)
		}
	}

	if err := res.validateFilters(); err != nil {
		return err
	}

	if err := res.validateLenses(); err != nil {
		return err
	}

	return res.validateActions()
}

func (res Resource[M, U]) Read(ctx context.Context, as *U, id int64) (map[string]any, error) {
	if err := res.Validate(); err != nil {
		return nil, err
	}
	record, err := res.find(ctx, as, id)
	if err != nil {
		return nil, err
	}
	if err := res.authorize(ctx, as, res.Policy.View, &record); err != nil {
		return nil, err
	}

	return res.ColumnValues(record), nil
}

func (res Resource[M, U]) ColumnLabels() map[string]string {
	labels := make(map[string]string, len(res.Fields))
	for _, field := range res.Fields {
		if field.isColumn() {
			labels[field.attribute] = field.label
		}
	}

	return labels
}

func (res Resource[M, U]) MorphName() string {
	return model.MorphName[M]()
}

func (res Resource[M, U]) ScopedIDs(ctx context.Context) (*db.Query, error) {
	query, err := res.scoped(ctx)
	if err != nil {
		return nil, err
	}

	return query.Select("id"), nil
}

func (res Resource[M, U]) ColumnValues(record any) map[string]any {
	typed, ok := record.(M)
	if !ok {
		return nil
	}
	columns := columnsOf[M]()
	values := reflect.ValueOf(typed)
	read := make(map[string]any, len(res.Fields))
	for _, field := range res.Fields {
		if field.isColumn() {
			read[field.attribute] = values.FieldByIndex(columns[field.attribute]).Interface()
		}
	}

	return read
}

func (res Resource[M, U]) Update(ctx context.Context, as *U, id int64, values map[string]any) error {
	if err := res.Validate(); err != nil {
		return err
	}
	typed, lists, err := res.validateForm(ctx, values, &id, true)
	if err != nil {
		return err
	}

	record, err := res.find(ctx, as, id)
	if err != nil {
		return err
	}
	if err := res.authorize(ctx, as, res.Policy.Update, &record); err != nil {
		return err
	}

	err = db.Transaction(ctx, func(ctx context.Context) error {
		if len(typed) > 0 {
			if err := model.Update(ctx, &record, typed); err != nil {
				return err
			}
		}
		if len(lists) == 0 {
			return nil
		}
		saved, err := res.find(ctx, as, id)
		if err != nil {
			return err
		}

		return res.saveChecklists(ctx, saved, lists)
	})
	if err != nil {
		return err
	}
	res.clearStaged(ctx, lists)

	return nil
}

func (res Resource[M, U]) Store(ctx context.Context, as *U, values map[string]any) (int64, error) {
	if err := res.Validate(); err != nil {
		return 0, err
	}
	if err := authorizeAbility(ctx, res.Policy.Create); err != nil {
		return 0, err
	}
	typed, lists, err := res.validateForm(ctx, values, nil, false)
	if err != nil {
		return 0, err
	}

	var record M
	fields := reflect.ValueOf(&record).Elem()
	columns := columnsOf[M]()
	if res.Defaults != nil {
		defaults, err := res.Defaults(ctx, as)
		if err != nil {
			return 0, err
		}
		for attribute, value := range defaults {
			index, ok := columns[attribute]
			if !ok {
				return 0, fmt.Errorf("panel: %s has no column %q for a default", res.Name, attribute)
			}
			fields.FieldByIndex(index).Set(reflect.ValueOf(value))
		}
	}
	for attribute, value := range typed {
		fields.FieldByIndex(columns[attribute]).Set(reflect.ValueOf(value))
	}
	id, err := db.TransactionValue(ctx, func(ctx context.Context) (int64, error) {
		if err := model.Create(ctx, &record); err != nil {
			return 0, err
		}
		if err := res.saveChecklists(ctx, record, lists); err != nil {
			return 0, err
		}

		return reflect.ValueOf(record).FieldByIndex(columns["id"]).Int(), nil
	})
	if err != nil {
		return 0, err
	}
	res.clearStaged(ctx, lists)

	return id, nil
}

func (res Resource[M, U]) saveChecklists(ctx context.Context, record M, lists map[string][]any) error {
	for _, field := range res.Fields {
		values, ok := lists[field.attribute]
		if !ok {
			continue
		}
		if field.isMedia() {
			if err := res.saveMedia(ctx, record, field, values); err != nil {
				return err
			}
			continue
		}
		if err := field.save(ctx, record, values); err != nil {
			return err
		}
	}

	return nil
}

func (res Resource[M, U]) loadChecklists(ctx context.Context, record M, view string, encoded map[string]any) error {
	for _, field := range res.Fields {
		if field.translatable() && field.visibleIn(view) {
			if err := field.loadTranslations(ctx, record, view, encoded); err != nil {
				return err
			}
			continue
		}
		if field.resolve != nil && field.visibleIn(view) {
			value, err := field.resolve(ctx, record)
			if err != nil {
				return err
			}
			encoded[field.attribute] = encodeValue(value)
			continue
		}
		if !field.listed() || !field.visibleIn(view) {
			continue
		}
		if field.isMedia() {
			values, err := res.mediaValues(ctx, record, field)
			if err != nil {
				return err
			}
			encoded[field.attribute] = values
			continue
		}
		values, err := field.load(ctx, record)
		if err != nil {
			return err
		}
		if values == nil {
			values = []any{}
		}
		encoded[field.attribute] = values
	}

	return nil
}

func (f Field) loadTranslations(ctx context.Context, record any, view string, encoded map[string]any) error {
	if view != "index" {
		encoded[f.attribute] = f.translations(encoded[f.attribute])

		return nil
	}
	shown, err := f.translate(ctx, record)
	if err != nil {
		return err
	}
	if shown == "" {
		shown = nil
	}
	encoded[f.attribute] = shown

	return nil
}

func (res Resource[M, U]) checkListed(ctx context.Context, field Field, value any) ([]any, string, error) {
	if field.isMedia() {
		references, message := field.checkMedia(value)

		return references, message, nil
	}
	if !field.tags() {
		return res.checkList(ctx, field, value)
	}
	names, message := field.checkTags(value)

	return names, message, nil
}

func (res Resource[M, U]) checkList(ctx context.Context, field Field, value any) ([]any, string, error) {
	posted, ok := value.([]any)
	if !ok {
		return nil, field.typeMessage("list"), nil
	}
	options, err := field.options(ctx)
	if err != nil {
		return nil, "", err
	}
	chosen := make([]any, 0, len(posted))
	for _, item := range posted {
		match, found := matchingOption(options, item)
		if !found {
			return nil, field.selectedMessage(), nil
		}
		chosen = append(chosen, match)
	}

	return chosen, "", nil
}

func matchingOption(options []Option, value any) (any, bool) {
	for _, option := range options {
		if fmt.Sprint(option.Value) == fmt.Sprint(value) {
			return option.Value, true
		}
	}

	return nil, false
}

func (res Resource[M, U]) Delete(ctx context.Context, as *U, id int64) error {
	if err := res.Validate(); err != nil {
		return err
	}
	record, err := res.find(ctx, as, id)
	if err != nil {
		return err
	}
	if err := res.authorize(ctx, as, res.Policy.Delete, &record); err != nil {
		return err
	}

	return model.Delete(ctx, &record)
}

func (res Resource[M, U]) validateForm(ctx context.Context, values map[string]any, id *int64, partial bool) (db.Values, map[string][]any, error) {
	declared := make(map[string]Field, len(res.Fields))
	for _, field := range res.Fields {
		if field.editable() {
			declared[field.attribute] = field
		}
	}
	columns := columnsOf[M]()
	model := reflect.TypeFor[M]()

	var invalid validation.Errors
	for attribute := range values {
		if _, ok := declared[attribute]; !ok {
			invalid.Add(attribute, fmt.Sprintf("%s has no editable field %q.", res.Name, attribute))
		}
	}

	typed := make(db.Values, len(values))
	lists := map[string][]any{}
	for _, field := range res.Fields {
		if !field.editable() {
			continue
		}
		value, present := values[field.attribute]
		if field.listed() {
			if !present {
				continue
			}
			if value == nil {
				value = []any{}
			}
			chosen, message, err := res.checkListed(ctx, field, value)
			if err != nil {
				return nil, nil, err
			}
			if message == "" && field.required && len(chosen) == 0 {
				message = field.requiredMessage()
			}
			if message != "" {
				invalid.Add(field.attribute, message)
				continue
			}
			lists[field.attribute] = chosen
			continue
		}
		if field.translatable() {
			if !present || value == nil {
				if field.required && (!partial || present) {
					invalid.Add(field.attribute, field.requiredMessage())
				}
				continue
			}
			translations, message := field.checkTranslations(value)
			if message != "" {
				invalid.Add(field.attribute, message)
				continue
			}
			converted, err := convert(translations, model.FieldByIndex(columns[field.attribute]).Type)
			if err != nil {
				return nil, nil, err
			}
			typed[field.attribute] = converted
			continue
		}
		if !present || value == nil || value == "" {
			if field.required && (!partial || present) {
				invalid.Add(field.attribute, field.requiredMessage())
			}
			continue
		}
		converted, message, err := checkValue(ctx, field, value, model.FieldByIndex(columns[field.attribute]).Type)
		if err != nil {
			return nil, nil, err
		}
		if message != "" {
			invalid.Add(field.attribute, message)
			continue
		}
		taken, err := res.valueTaken(ctx, field, converted, id)
		if err != nil {
			return nil, nil, err
		}
		if taken {
			invalid.Add(field.attribute, field.takenMessage())
			continue
		}
		typed[field.attribute] = converted
	}
	if len(invalid) > 0 {
		return nil, nil, &web.InputError{Fields: invalid}
	}

	return typed, lists, nil
}

func checkValue(ctx context.Context, field Field, value any, target reflect.Type) (any, string, error) {
	converted, err := convert(value, target)
	if err != nil {
		return nil, field.typeMessage(describe(target)), nil
	}
	converted, message := field.normalize(converted)
	if message != "" {
		return nil, message, nil
	}
	if message := field.boundsMessage(converted); message != "" {
		return nil, message, nil
	}
	allowed, err := field.allowsOption(ctx, converted)
	if err != nil {
		return nil, "", err
	}
	if !allowed {
		return nil, field.selectedMessage(), nil
	}
	if message := field.ruleMessage(converted); message != "" {
		return nil, message, nil
	}

	return converted, "", nil
}

func (res Resource[M, U]) valueTaken(ctx context.Context, field Field, value any, id *int64) (bool, error) {
	if !field.unique {
		return false, nil
	}
	query := model.Query[M]().WhereEq(field.attribute, value)
	if id != nil {
		query = query.WhereNe("id", *id)
	}

	return query.Exists(ctx)
}

func (res Resource[M, U]) find(ctx context.Context, as *U, id int64) (M, error) {
	query := model.Query[M]()
	if res.Scope != nil {
		scoped, err := res.Scope(ctx, as, query)
		if err != nil {
			var zero M

			return zero, err
		}
		query = scoped
	}

	return query.Find(ctx, id)
}

func convert(value any, target reflect.Type) (any, error) {
	if value == nil {
		if target.Kind() != reflect.Pointer {
			return nil, errors.New("is required")
		}

		return reflect.Zero(target).Interface(), nil
	}

	encoded, err := json.Marshal(value)
	if err != nil {
		return nil, fmt.Errorf("must be a %s", target)
	}
	converted := reflect.New(target)
	if err := json.Unmarshal(encoded, converted.Interface()); err != nil {
		return nil, fmt.Errorf("must be a %s", describe(target))
	}

	return converted.Elem().Interface(), nil
}

func describe(target reflect.Type) string {
	if target == reflect.TypeFor[date.Date]() {
		return "date"
	}
	if target == reflect.TypeFor[numeric.Decimal]() {
		return "decimal number"
	}
	switch target.Kind() {
	case reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64,
		reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64:
		return "whole number"
	case reflect.Float32, reflect.Float64:
		return "number"
	case reflect.String:
		return "text value"
	case reflect.Bool:
		return "true or false value"
	}

	return target.String()
}

func fieldLabel(field Field) string {
	if field.label != "" {
		return field.label
	}

	return field.attribute
}

func (res Resource[M, U]) authorize(ctx context.Context, as *U, ability func(*M) auth.Ability[U], record *M) error {
	if ability == nil {
		return auth.Deny("This action is unauthorized.")
	}

	return auth.AuthorizeFor(ctx, as, ability(record))
}

func columnsOf[M any]() map[string][]int {
	fields := db.Fields(reflect.TypeFor[M]())
	columns := make(map[string][]int, len(fields))
	for _, field := range fields {
		columns[field.Column] = field.Index
	}

	return columns
}
