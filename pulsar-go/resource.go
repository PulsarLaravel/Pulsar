package panel

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"reflect"

	"go.laravel.com/auth"
	"go.laravel.com/db"
	"go.laravel.com/model"
	"go.laravel.com/validation"
	"go.laravel.com/web"
)

type Field struct {
	Attribute string
	Label     string
	Kind      string
}

type Policy[M, U any] struct {
	View   func(record *M) auth.Ability[U]
	Update func(record *M) auth.Ability[U]
}

type Resource[M, U any] struct {
	Name   string
	Fields []Field
	Policy Policy[M, U]
}

func (res Resource[M, U]) Validate() error {
	columns := columnsOf[M]()
	for _, field := range res.Fields {
		if _, ok := columns[field.Attribute]; !ok {
			return fmt.Errorf("panel: %s has no column %q", res.Name, field.Attribute)
		}
	}

	return nil
}

func (res Resource[M, U]) Read(ctx context.Context, as *U, id int64) (map[string]any, error) {
	if err := res.Validate(); err != nil {
		return nil, err
	}
	record, err := model.Find[M](ctx, id)
	if err != nil {
		return nil, err
	}
	if err := res.authorize(ctx, as, res.Policy.View, &record); err != nil {
		return nil, err
	}

	columns := columnsOf[M]()
	values := reflect.ValueOf(record)
	read := make(map[string]any, len(res.Fields))
	for _, field := range res.Fields {
		read[field.Attribute] = values.FieldByIndex(columns[field.Attribute]).Interface()
	}

	return read, nil
}

func (res Resource[M, U]) Update(ctx context.Context, as *U, id int64, values map[string]any) error {
	if err := res.Validate(); err != nil {
		return err
	}
	typed, err := res.coerce(values)
	if err != nil {
		return err
	}

	record, err := model.Find[M](ctx, id)
	if err != nil {
		return err
	}
	if err := res.authorize(ctx, as, res.Policy.Update, &record); err != nil {
		return err
	}

	_, err = model.Query[M]().WhereEq("id", id).Update(ctx, typed)

	return err
}

func (res Resource[M, U]) coerce(values map[string]any) (db.Values, error) {
	declared := make(map[string]Field, len(res.Fields))
	for _, field := range res.Fields {
		declared[field.Attribute] = field
	}
	columns := columnsOf[M]()
	model := reflect.TypeFor[M]()

	var invalid validation.Errors
	typed := make(db.Values, len(values))
	for attribute, value := range values {
		field, ok := declared[attribute]
		if !ok {
			invalid.Add(attribute, fmt.Sprintf("%s has no editable field %q.", res.Name, attribute))
			continue
		}
		converted, err := convert(value, model.FieldByIndex(columns[attribute]).Type)
		if err != nil {
			invalid.Add(attribute, fmt.Sprintf("The %s field %s.", fieldLabel(field), err.Error()))
			continue
		}
		typed[attribute] = converted
	}
	if len(invalid) > 0 {
		return nil, &web.InputError{Fields: invalid}
	}

	return typed, nil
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
	if field.Label != "" {
		return field.Label
	}

	return field.Attribute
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
