package panel

import (
	"context"
	"encoding/json"
	"fmt"
	"maps"
	"net/url"
	"reflect"
	"regexp"
	"slices"
	"strings"
	"unicode/utf8"

	"go.laravel.com/numeric"
)

type Option struct {
	Value any
	Label string
	Group string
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
	unsortable bool
	options    func(ctx context.Context) ([]Option, error)
	messages   map[string]string
	hideIndex  bool
	hideDetail bool
	hideForm   bool
	variants   map[string]string
	places     *int
	minDecimal *numeric.Decimal
	maxDecimal *numeric.Decimal
	related    string
	foreignKey string
	morphName  string
	morphTypes []MorphTypeMapping
	filterable bool
	load       func(ctx context.Context, record any) ([]any, error)
	save       func(ctx context.Context, record any, values []any) error
	computed   func(record any) any
	resolve    func(ctx context.Context, record any) (any, error)
	locales    []string
	rules      []func(value any) string
	translate  func(ctx context.Context, record any) (any, error)
	linkText   *string
	media      *mediaHooks
	accept     []string
	maxSize    int64
	maxFiles   int
	parent     bool
	collapsed  bool
	tab        string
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

func Badge(label, attribute string) Field {
	return Field{component: "badge", label: label, attribute: attribute, hideForm: true}
}

func Color(label, attribute string) Field {
	return Field{component: "color", label: label, attribute: attribute}
}

func URL(label, attribute string) Field {
	return Field{component: "url", label: label, attribute: attribute}
}

func (f Field) LinkText(text string) Field {
	f.linkText = &text

	return f
}

func Decimal(label, attribute string) Field {
	return Field{component: "decimal", label: label, attribute: attribute}
}

func (f Field) Map(variants map[string]string) Field {
	f.variants = maps.Clone(variants)

	return f
}

func (f Field) Places(places int) Field {
	f.places = &places

	return f
}

func (f Field) MinDecimal(min string) Field {
	bound := numeric.MustParse(min)
	f.minDecimal = &bound

	return f
}

func (f Field) MaxDecimal(max string) Field {
	bound := numeric.MustParse(max)
	f.maxDecimal = &bound

	return f
}

func Checklist[M any](label, attribute string, options func(ctx context.Context) ([]Option, error), load func(ctx context.Context, record M) ([]any, error), save func(ctx context.Context, record M, values []any) error) Field {
	return Field{
		component: "checklist",
		label:     label,
		attribute: attribute,
		options:   options,
		hideIndex: true,
		load: func(ctx context.Context, record any) ([]any, error) {
			return load(ctx, record.(M))
		},
		save: func(ctx context.Context, record any, values []any) error {
			return save(ctx, record.(M), values)
		},
	}
}

func Computed[M any](field Field, read func(record M) any) Field {
	field.computed = func(record any) any {
		return read(record.(M))
	}
	field.hideForm = true

	return field
}

func Translatable[M any](field Field, display func(ctx context.Context, record M) (any, error)) Field {
	field.translate = func(ctx context.Context, record any) (any, error) {
		return display(ctx, record.(M))
	}

	return field
}

func (f Field) Locales(locales ...string) Field {
	f.locales = slices.Clone(locales)

	return f
}

func (f Field) Rule(check func(value any) string) Field {
	f.rules = append(slices.Clone(f.rules), check)

	return f
}

func (f Field) ruleMessage(value any) string {
	reflected := reflect.ValueOf(value)
	if reflected.Kind() == reflect.Pointer && !reflected.IsNil() {
		value = reflected.Elem().Interface()
	}
	for _, check := range f.rules {
		if message := check(value); message != "" {
			return message
		}
	}

	return ""
}

func (f Field) Attribute() string {
	return f.attribute
}

func (f Field) translatable() bool {
	return f.translate != nil
}

func (f Field) translations(value any) map[string]any {
	stored := map[string]any{}
	if encoded, err := json.Marshal(value); err == nil {
		json.Unmarshal(encoded, &stored)
	}
	translations := make(map[string]any, len(f.locales))
	for _, locale := range f.locales {
		text, _ := stored[locale].(string)
		translations[locale] = text
	}

	return translations
}

func (f Field) checkTranslations(value any) (map[string]string, string) {
	if value == nil {
		value = map[string]any{}
	}
	posted, ok := value.(map[string]any)
	if !ok {
		return nil, f.message("translations", "The :attribute field must be a set of translations.")
	}
	translations := map[string]string{}
	for locale, item := range posted {
		if !slices.Contains(f.locales, locale) {
			return nil, f.message("translation_locale", "The :attribute field has no :locale translation.", ":locale", locale)
		}
		if item == nil {
			continue
		}
		text, ok := item.(string)
		if !ok {
			return nil, f.message("translations", "The :attribute field must be a set of translations.")
		}
		if text == "" {
			continue
		}
		one := f
		one.label = f.label + " (" + strings.ToUpper(locale) + ")"
		normalized, message := one.normalize(text)
		if message == "" {
			message = one.boundsMessage(normalized)
		}
		if message != "" {
			return nil, message
		}
		translations[locale] = text
	}
	if f.required && translations[f.locales[0]] == "" {
		return nil, f.requiredMessage()
	}

	return translations, ""
}

func ComputedContext[M any](field Field, resolve func(ctx context.Context, record M) (any, error)) Field {
	field.computed = func(record any) any {
		return nil
	}
	field.resolve = func(ctx context.Context, record any) (any, error) {
		return resolve(ctx, record.(M))
	}
	field.hideForm = true

	return field
}

func (f Field) checklist() bool {
	return f.component == "checklist"
}

func (f Field) tags() bool {
	return f.component == "tags"
}

func (f Field) listed() bool {
	return f.checklist() || f.tags() || f.isMedia()
}

func (f Field) markdown() bool {
	return f.component == "markdown"
}

func Markdown(label, attribute string) Field {
	return Field{component: "markdown", label: label, attribute: attribute, hideIndex: true}
}

func Tags[M any](label, attribute string, suggest func(ctx context.Context) ([]string, error), load func(ctx context.Context, record M) ([]string, error), save func(ctx context.Context, record M, names []string) error) Field {
	return Field{
		component: "tags",
		label:     label,
		attribute: attribute,
		hideIndex: true,
		options: func(ctx context.Context) ([]Option, error) {
			names, err := suggest(ctx)
			if err != nil {
				return nil, err
			}
			options := make([]Option, 0, len(names))
			for _, name := range names {
				options = append(options, Option{Value: name, Label: name})
			}

			return options, nil
		},
		load: func(ctx context.Context, record any) ([]any, error) {
			names, err := load(ctx, record.(M))
			if err != nil {
				return nil, err
			}
			values := make([]any, 0, len(names))
			for _, name := range names {
				values = append(values, name)
			}

			return values, nil
		},
		save: func(ctx context.Context, record any, values []any) error {
			names := make([]string, 0, len(values))
			for _, value := range values {
				names = append(names, value.(string))
			}

			return save(ctx, record.(M), names)
		},
	}
}

const (
	maxTags      = 20
	maxTagLength = 50
)

func (f Field) checkTags(value any) ([]any, string) {
	posted, ok := value.([]any)
	if !ok {
		return nil, f.typeMessage("list")
	}
	names := make([]any, 0, len(posted))
	for _, item := range posted {
		text, ok := item.(string)
		if !ok {
			return nil, f.typeMessage("list")
		}
		name := strings.TrimSpace(text)
		if name == "" || slices.Contains(names, any(name)) {
			continue
		}
		if utf8.RuneCountInString(name) > maxTagLength {
			return nil, f.message("tag_max", "Each tag may not be longer than 50 characters.")
		}
		names = append(names, name)
	}
	if len(names) > maxTags {
		return nil, f.message("tags_max", "There may not be more than 20 tags.")
	}

	return names, ""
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

func (f Field) Sortable(on bool) Field {
	f.unsortable = !on

	return f
}

func (f Field) HideFromIndex() Field {
	f.hideIndex = true

	return f
}

func (f Field) Parent() Field {
	if !f.belongsTo() {
		panic(fmt.Sprintf("panel: Parent() needs a BelongsTo field, and %q is %s", f.attribute, f.component))
	}
	f.parent = true

	return f
}

func (f Field) Collapsed() Field {
	f.requireRelationCard("Collapsed()")
	f.collapsed = true

	return f
}

func (f Field) Tab(name string) Field {
	f.requireRelationCard("Tab()")
	f.tab = name

	return f
}

func (f Field) requireRelationCard(builder string) {
	if f.hasMany() || f.morphMany() {
		return
	}
	panic(fmt.Sprintf("panel: %s needs a HasMany or MorphMany field, and %q is %s", builder, f.attribute, f.component))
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
		"sortable":  f.sortable(),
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
	if f.translatable() {
		descriptor["locales"] = f.locales
	}
	if f.component == "url" {
		descriptor["link_text"] = nil
		if f.linkText != nil {
			descriptor["link_text"] = *f.linkText
		}
	}
	if f.suffix != "" {
		descriptor["suffix"] = f.suffix
	}
	if f.grouped {
		descriptor["grouped"] = true
	}
	if f.related != "" {
		descriptor["resource"] = f.related
	}
	if f.parent {
		descriptor["parent"] = true
	}
	if f.hasMany() || f.morphMany() {
		descriptor["collapsed"] = f.collapsed
		descriptor["tab"] = nil
		if f.tab != "" {
			descriptor["tab"] = f.tab
		}
	}
	if f.variants != nil {
		descriptor["map"] = f.variants
	}
	if f.places != nil {
		descriptor["places"] = *f.places
	}
	if f.minDecimal != nil {
		descriptor["min"] = f.minDecimal.String()
	}
	if f.maxDecimal != nil {
		descriptor["max"] = f.maxDecimal.String()
	}
	if f.markdown() {
		descriptor["rendered"] = markdownRenderer(ctx) != nil
	}
	if f.isMedia() {
		f.mediaDescriptor(descriptor)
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
	if f.belongsTo() {
		return relationAllows(ctx, f, value)
	}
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
		described := map[string]any{"value": option.Value, "label": option.Label}
		if option.Group != "" {
			described["group"] = option.Group
		}
		maps = append(maps, described)
	}

	return maps
}

var hexColor = regexp.MustCompile(`^#[0-9a-fA-F]{6}$`)

func (f Field) normalize(value any) (any, string) {
	switch f.component {
	case "color":
		text, _ := value.(string)
		if !hexColor.MatchString(text) {
			return nil, f.message("color", "The :attribute field must be a hex color like #1e3a8a.")
		}

		return strings.ToLower(text), ""
	case "url":
		if !webAddress(value) {
			return nil, f.message("url", "The :attribute field must be a valid URL.")
		}

		return value, ""
	case "decimal":
		number, _ := value.(numeric.Decimal)

		return number, f.decimalMessage(number)
	}

	return value, ""
}

func webAddress(value any) bool {
	text, _ := value.(string)
	if pointer, ok := value.(*string); ok && pointer != nil {
		text = *pointer
	}
	parsed, err := url.Parse(text)
	if err != nil {
		return false
	}

	return (parsed.Scheme == "http" || parsed.Scheme == "https") && parsed.Host != ""
}

func (f Field) decimalMessage(number numeric.Decimal) string {
	if f.places != nil && number.Scale() > *f.places {
		return f.message("places", "The :attribute field may have at most :places decimal places.", ":places", fmt.Sprint(*f.places))
	}
	if f.minDecimal != nil && number.Cmp(*f.minDecimal) < 0 {
		return f.message("min", "The :attribute field must be at least :min.", ":min", f.minDecimal.String())
	}
	if f.maxDecimal != nil && number.Cmp(*f.maxDecimal) > 0 {
		return f.message("max", "The :attribute field must not be greater than :max.", ":max", f.maxDecimal.String())
	}

	return ""
}
