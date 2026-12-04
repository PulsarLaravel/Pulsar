package panel

import (
	"context"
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
	if err := res.rejectUndeclared(values); err != nil {
		return err
	}

	record, err := model.Find[M](ctx, id)
	if err != nil {
		return err
	}
	if err := res.authorize(ctx, as, res.Policy.Update, &record); err != nil {
		return err
	}

	_, err = model.Query[M]().WhereEq("id", id).Update(ctx, db.Values(values))

	return err
}

func (res Resource[M, U]) rejectUndeclared(values map[string]any) error {
	declared := make(map[string]bool, len(res.Fields))
	for _, field := range res.Fields {
		declared[field.Attribute] = true
	}

	var invalid validation.Errors
	for attribute := range values {
		if !declared[attribute] {
			invalid.Add(attribute, fmt.Sprintf("%s has no editable field %q.", res.Name, attribute))
		}
	}
	if len(invalid) == 0 {
		return nil
	}

	return &web.InputError{Fields: invalid}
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
