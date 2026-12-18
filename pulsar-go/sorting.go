package panel

import (
	"slices"
	"strings"
	"unicode"
	"unicode/utf8"

	"go.laravel.com/model"
)

// Order is one column of a declared default order, made with Asc or Desc.
type Order struct {
	column     string
	descending bool
}

// Asc orders by column, smallest first: Asc("name") lists A to Z.
func Asc(column string) Order {
	return Order{column: column}
}

// Desc orders by column, largest first: Desc("created_at") lists newest first.
func Desc(column string) Order {
	return Order{column: column, descending: true}
}

func (order Order) direction() string {
	if order.descending {
		return "desc"
	}

	return "asc"
}

func (f Field) sortable() bool {
	return f.isColumn() && !f.translatable() && !f.unsortable
}

// listSort is the order a listing's rows follow: the sort the visitor chose,
// when the request names a sortable index column, else the declared default.
type listSort struct {
	chosen   *Order
	defaults []Order
}

// sortOf reads the chosen sort from the request against the shown fields.
// Defaults are the lens's or resource's declared order; with none, newest first.
func sortOf(fields []Field, attribute, direction string, defaults []Order) listSort {
	if len(defaults) == 0 {
		defaults = []Order{Desc("id")}
	}

	return listSort{chosen: declaredSort(fields, attribute, direction), defaults: defaults}
}

func declaredSort(fields []Field, attribute, direction string) *Order {
	if direction != "asc" && direction != "desc" {
		return nil
	}
	for _, field := range fields {
		if field.attribute == attribute && field.visibleIn("index") && field.sortable() {
			return &Order{column: field.attribute, descending: direction == "desc"}
		}
	}

	return nil
}

// orders lists the columns the rows follow: the chosen column or the default,
// then id desc unless one of them already is id.
func (sort listSort) orders() []Order {
	orders := sort.defaults
	if sort.chosen != nil {
		orders = []Order{*sort.chosen}
	}
	if slices.ContainsFunc(orders, func(order Order) bool { return order.column == "id" }) {
		return orders
	}

	return append(slices.Clone(orders), Desc("id"))
}

// sorted orders the query. A Scope narrows rows and never orders them, so any
// order it set is replaced and the reported sort is always the true one.
func sorted[M any](query *model.Builder[M], sort listSort) *model.Builder[M] {
	query = query.Reorder()
	for _, order := range sort.orders() {
		if order.descending {
			query = query.OrderByDesc(order.column)
			continue
		}
		query = query.OrderBy(order.column)
	}

	return query
}

// prop describes the effective first order and the default's for the page.
// The label comes from the first field list declaring the column.
func (sort listSort) prop(fields ...[]Field) map[string]any {
	effective := sort.defaults[0]
	if sort.chosen != nil {
		effective = *sort.chosen
	}

	return map[string]any{
		"field":             effective.column,
		"direction":         effective.direction(),
		"label":             sortLabel(effective, fields),
		"default":           sort.chosen == nil,
		"default_field":     sort.defaults[0].column,
		"default_direction": sort.defaults[0].direction(),
	}
}

func sortLabel(order Order, lists [][]Field) string {
	if order.column == "id" {
		if order.descending {
			return "Newest first"
		}

		return "Oldest first"
	}
	for _, fields := range lists {
		for _, field := range fields {
			if field.attribute == order.column && field.label != "" {
				return field.label
			}
		}
	}
	words := strings.ReplaceAll(order.column, "_", " ")
	first, size := utf8.DecodeRuneInString(words)
	if size == 0 {
		return ""
	}

	return string(unicode.ToUpper(first)) + words[size:]
}
