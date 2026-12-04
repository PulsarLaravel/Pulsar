package panel

import "context"

type Option struct {
	Value any
	Label string
}

type Field struct {
	component  string
	label      string
	attribute  string
	required   bool
	min        *int64
	max        *int64
	suffix     string
	grouped    bool
	unique     bool
	searchable bool
	options    func(ctx context.Context) ([]Option, error)
	hideIndex  bool
	hideDetail bool
	hideForm   bool
}

func Text(label, attribute string) Field {
	return Field{component: "text", label: label, attribute: attribute}
}

func Number(label, attribute string) Field {
	return Field{component: "number", label: label, attribute: attribute}
}

func Select(label, attribute string, options func(ctx context.Context) ([]Option, error)) Field {
	return Field{component: "select", label: label, attribute: attribute, options: options}
}

func DateTime(label, attribute string) Field {
	return Field{component: "datetime", label: label, attribute: attribute, hideForm: true}
}

func (f Field) Required() Field {
	f.required = true

	return f
}

func (f Field) Min(n int64) Field {
	f.min = &n

	return f
}

func (f Field) Max(n int64) Field {
	f.max = &n

	return f
}

func (f Field) Suffix(suffix string) Field {
	f.suffix = suffix

	return f
}

func (f Field) Grouped() Field {
	f.grouped = true

	return f
}

func (f Field) Unique() Field {
	f.unique = true

	return f
}

func (f Field) Searchable() Field {
	f.searchable = true

	return f
}

func (f Field) HideFromIndex() Field {
	f.hideIndex = true

	return f
}

func (f Field) HideFromDetail() Field {
	f.hideDetail = true

	return f
}

func (f Field) HideFromForm() Field {
	f.hideForm = true

	return f
}

func (f Field) Descriptor(ctx context.Context) (map[string]any, error) {
	descriptor := map[string]any{
		"attribute": f.attribute,
		"label":     f.label,
		"component": f.component,
		"required":  f.required,
		"visibility": map[string]bool{
			"index":  !f.hideIndex,
			"detail": !f.hideDetail,
			"form":   !f.hideForm,
		},
	}
	if f.min != nil {
		descriptor["min"] = *f.min
	}
	if f.max != nil {
		descriptor["max"] = *f.max
	}
	if f.suffix != "" {
		descriptor["suffix"] = f.suffix
	}
	if f.grouped {
		descriptor["grouped"] = true
	}
	if f.options != nil {
		options, err := f.options(ctx)
		if err != nil {
			return nil, err
		}
		descriptor["options"] = optionMaps(options)
	}

	return descriptor, nil
}

func (f Field) editable() bool {
	return !f.hideForm
}

func (f Field) visibleIn(view string) bool {
	switch view {
	case "index":
		return !f.hideIndex
	case "detail":
		return !f.hideDetail
	}

	return !f.hideForm
}

func optionMaps(options []Option) []map[string]any {
	maps := make([]map[string]any, 0, len(options))
	for _, option := range options {
		maps = append(maps, map[string]any{"value": option.Value, "label": option.Label})
	}

	return maps
}
