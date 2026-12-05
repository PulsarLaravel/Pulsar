package panel

import (
	"context"
	"fmt"
	"net/url"
	"regexp"
	"slices"
	"strings"
	"unicode"
	"unicode/utf8"

	"go.laravel.com/auth"
	"go.laravel.com/date"
	"go.laravel.com/model"
)

type Filter[M, U any] struct {
	key     string
	label   string
	kind    string
	options func(ctx context.Context) ([]Option, error)
	apply   func(ctx context.Context, as *U, query *model.Builder[M], input filterInput) (*model.Builder[M], error)
}

type filterInput struct {
	selected any
	from     *date.Date
	to       *date.Date
}

var filterKey = regexp.MustCompile(`^[a-z][a-z0-9_]*$`)

func SelectFilter[M, U any](key, label string, options func(ctx context.Context) ([]Option, error), apply func(ctx context.Context, as *U, query *model.Builder[M], value string) (*model.Builder[M], error)) Filter[M, U] {
	return Filter[M, U]{key: key, label: label, kind: "select", options: options, apply: func(ctx context.Context, as *U, query *model.Builder[M], input filterInput) (*model.Builder[M], error) {
		return apply(ctx, as, query, fmt.Sprint(input.selected))
	}}
}

func BooleanFilter[M, U any](key, label string, apply func(ctx context.Context, as *U, query *model.Builder[M]) (*model.Builder[M], error)) Filter[M, U] {
	return Filter[M, U]{key: key, label: label, kind: "boolean", apply: func(ctx context.Context, as *U, query *model.Builder[M], _ filterInput) (*model.Builder[M], error) {
		return apply(ctx, as, query)
	}}
}

func DateRangeFilter[M, U any](key, label string, apply func(ctx context.Context, as *U, query *model.Builder[M], from, to *date.Date) (*model.Builder[M], error)) Filter[M, U] {
	return Filter[M, U]{key: key, label: label, kind: "date_range", apply: func(ctx context.Context, as *U, query *model.Builder[M], input filterInput) (*model.Builder[M], error) {
		return apply(ctx, as, query, input.from, input.to)
	}}
}

func (f Field) Filterable() Field {
	f.filterable = true

	return f
}

func (f Field) filterKind() string {
	switch f.component {
	case "select", "badge", "belongs_to":
		return "select"
	case "date", "datetime":
		return "date_range"
	}

	return ""
}

func fieldFilter[M, U any](field Field) Filter[M, U] {
	filter := Filter[M, U]{key: field.attribute, label: field.label, kind: field.filterKind(), options: field.filterOptions()}
	if filter.kind == "date_range" {
		filter.apply = func(_ context.Context, _ *U, query *model.Builder[M], input filterInput) (*model.Builder[M], error) {
			if input.from != nil {
				query = query.WhereDate(field.attribute, ">=", input.from.String())
			}
			if input.to != nil {
				query = query.WhereDate(field.attribute, "<=", input.to.String())
			}

			return query, nil
		}

		return filter
	}
	filter.apply = func(_ context.Context, _ *U, query *model.Builder[M], input filterInput) (*model.Builder[M], error) {
		return query.WhereEq(field.attribute, input.selected), nil
	}

	return filter
}

func (f Field) filterOptions() func(ctx context.Context) ([]Option, error) {
	switch f.component {
	case "select":
		return f.options
	case "badge":
		return func(context.Context) ([]Option, error) {
			return variantOptions(f.variants), nil
		}
	case "belongs_to":
		return func(ctx context.Context) ([]Option, error) {
			target, _, err := relatedResource(ctx, f.related)
			if err != nil {
				return nil, err
			}

			return target.relationOptions(ctx)
		}
	}

	return nil
}

func variantOptions(variants map[string]string) []Option {
	keys := slices.Sorted(func(yield func(string) bool) {
		for key := range variants {
			if !yield(key) {
				return
			}
		}
	})
	options := make([]Option, 0, len(keys))
	for _, key := range keys {
		options = append(options, Option{Value: key, Label: capitalize(key)})
	}

	return options
}

func capitalize(text string) string {
	first, size := utf8.DecodeRuneInString(text)
	if size == 0 {
		return text
	}

	return string(unicode.ToUpper(first)) + text[size:]
}

func (res Resource[M, U]) filterList() []Filter[M, U] {
	filters := []Filter[M, U]{}
	for _, field := range res.Fields {
		if field.filterable {
			filters = append(filters, fieldFilter[M, U](field))
		}
	}

	return append(filters, res.Filters...)
}

func (res Resource[M, U]) validateFilters() error {
	for _, field := range res.Fields {
		if field.filterable && field.filterKind() == "" {
			return fmt.Errorf("panel: field %q on %q can't be filtered", field.attribute, res.Key)
		}
	}
	seen := map[string]bool{}
	for _, filter := range res.filterList() {
		if !filterKey.MatchString(filter.key) {
			return fmt.Errorf("panel: filter key %q on %q must start with a lowercase letter and use only lowercase letters, digits and underscores", filter.key, res.Key)
		}
		if seen[filter.key] {
			return fmt.Errorf("panel: two filters on %q use the key %q", res.Key, filter.key)
		}
		seen[filter.key] = true
	}

	return nil
}

func (res Resource[M, U]) filtered(ctx context.Context, query *model.Builder[M], params url.Values) (*model.Builder[M], []map[string]any, error) {
	descriptors := []map[string]any{}
	for _, filter := range res.filterList() {
		descriptor := map[string]any{"key": filter.key, "label": filter.label, "kind": filter.kind}
		var options []Option
		if filter.kind == "select" {
			loaded, err := filter.options(ctx)
			if err != nil {
				return nil, nil, err
			}
			options = loaded
			descriptor["options"] = optionMaps(options)
		}
		input, value := filter.read(params, options)
		descriptor["value"] = value
		descriptors = append(descriptors, descriptor)
		if value == nil {
			continue
		}
		filtered, err := narrowed(query, func(group *model.Builder[M]) (*model.Builder[M], error) {
			return filter.apply(ctx, auth.User[U](ctx), group, input)
		})
		if err != nil {
			return nil, nil, err
		}
		query = filtered
	}

	return query, descriptors, nil
}

func (filter Filter[M, U]) read(params url.Values, options []Option) (filterInput, any) {
	name := "filter_" + filter.key
	switch filter.kind {
	case "boolean":
		if params.Get(name) != "1" {
			return filterInput{}, nil
		}

		return filterInput{}, true
	case "date_range":
		from := parseFilterDate(params.Get(name + "_from"))
		to := parseFilterDate(params.Get(name + "_to"))
		if from == nil && to == nil {
			return filterInput{}, nil
		}

		return filterInput{from: from, to: to}, map[string]any{"from": dateText(from), "to": dateText(to)}
	}
	raw := params.Get(name)
	if raw == "" {
		return filterInput{}, nil
	}
	for _, option := range options {
		if fmt.Sprint(option.Value) == raw {
			return filterInput{selected: option.Value}, option.Value
		}
	}

	return filterInput{}, nil
}

func parseFilterDate(text string) *date.Date {
	if strings.TrimSpace(text) == "" {
		return nil
	}
	parsed, err := date.Parse(text)
	if err != nil {
		return nil
	}

	return &parsed
}

func dateText(value *date.Date) any {
	if value == nil {
		return nil
	}

	return value.String()
}
