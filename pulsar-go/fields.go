package panel

import (
	"context"
	"fmt"
	"maps"
	"strings"
	"unicode/utf8"
)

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
	messages   map[string]string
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

func Date(label, attribute string) Field {
	return Field{component: "date", label: label, attribute: attribute}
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

func (f Field) lowerLabel() string {
	return strings.ToLower(fieldLabel(f))
}

func (f Field) Messages(messages map[string]string) Field {
	merged := make(map[string]string, len(f.messages)+len(messages))
	maps.Copy(merged, f.messages)
	maps.Copy(merged, messages)
	f.messages = merged

	return f
}

func (f Field) message(rule, fallback string, replacements ...string) string {
	template, ok := f.messages[rule]
	if !ok {
		template = fallback
	}
	pairs := append([]string{":attribute", f.lowerLabel()}, replacements...)

	return strings.NewReplacer(pairs...).Replace(template)
}

func (f Field) requiredMessage() string {
	return f.message("required", "The :attribute field is required.")
}

func (f Field) selectedMessage() string {
	return f.message("selected", "The selected :attribute is invalid.")
}

func (f Field) takenMessage() string {
	return f.message("unique", "The :attribute has already been taken.")
}

func (f Field) typeMessage(kind string) string {
	return f.message("type", "The :attribute field must be a :kind.", ":kind", kind)
}

func (f Field) boundsMessage(value any) string {
	if text, ok := value.(string); ok {
		length := utf8.RuneCountInString(text)
		if f.max != nil && int64(length) > *f.max {
			return f.message("max", "The :attribute field must not be longer than :max characters.", ":max", fmt.Sprint(*f.max))
		}

		return ""
	}
	number, ok := value.(int64)
	if !ok {
		return ""
	}
	if f.min != nil && number < *f.min {
		return f.message("min", "The :attribute field must be at least :min.", ":min", fmt.Sprint(*f.min))
	}
	if f.max != nil && number > *f.max {
		return f.message("max", "The :attribute field must not be greater than :max.", ":max", fmt.Sprint(*f.max))
	}

	return ""
}

func (f Field) allowsOption(ctx context.Context, value any) (bool, error) {
	if f.options == nil {
		return true, nil
	}
	options, err := f.options(ctx)
	if err != nil {
		return false, err
	}
	for _, option := range options {
		if option.Value == value {
			return true, nil
		}
	}

	return false, nil
}

func optionMaps(options []Option) []map[string]any {
	maps := make([]map[string]any, 0, len(options))
	for _, option := range options {
		maps = append(maps, map[string]any{"value": option.Value, "label": option.Label})
	}

	return maps
}
