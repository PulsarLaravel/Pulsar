package panel

import (
	"context"
	"encoding/json"
	"fmt"
	"reflect"
	"regexp"
	"strings"

	"go.laravel.com/auth"
	"go.laravel.com/date"
)

type Block = map[string]any

type ToolDefinition interface {
	ToolName() string
	entry() tool
	handled() bool
}

type Tool[In, U any] struct {
	Name        string
	Title       string
	Description string
	ReadOnly    bool
	Features    []string
	Can         func(ctx context.Context, as *U) (bool, error)
	Handle      func(ctx context.Context, as *U, input In) ([]Block, error)
}

var toolNamePattern = regexp.MustCompile(`^[a-z][a-z0-9_]{0,63}$`)

type toolGateKey struct{}

func TextBlock(text string) Block {
	return Block{"type": "text", "text": text}
}

func SearchRecords(ctx context.Context, definition ResourceDefinition, search string, filters map[string]string, page int) (Block, error) {
	arguments := map[string]any{"search": search, "page": float64(page)}
	values := map[string]any{}
	for name, value := range filters {
		values[name] = value
	}
	arguments["filters"] = values
	for _, each := range definition.tools(func(key string) string { return key }) {
		if each.name != toolName(definition.ResourceKey())+"_search" {
			continue
		}
		blocks, err := each.call(ctx, arguments)
		if err != nil {
			return nil, err
		}

		return blocks[0], nil
	}

	return nil, fmt.Errorf("panel: %s has no search", definition.ResourceKey())
}

func (definition Tool[In, U]) ToolName() string {
	return definition.Name
}

func (definition Tool[In, U]) handled() bool {
	return definition.Handle != nil
}

func (definition Tool[In, U]) entry() tool {
	return tool{
		name:        definition.Name,
		title:       definition.Title,
		description: definition.Description,
		schema: func(context.Context) (map[string]any, error) {
			return inputSchema(reflect.TypeFor[In]()), nil
		},
		readOnly:    definition.ReadOnly,
		destructive: false,
		features:    definition.Features,
		listed: func(ctx context.Context) (bool, error) {
			as := auth.User[U](ctx)
			if definition.Can != nil {
				allowed, err := definition.Can(ctx, as)
				if err != nil || !allowed {
					return false, err
				}
			}
			gate, ok := ctx.Value(toolGateKey{}).(func(ctx context.Context, name string) (bool, error))
			if !ok {
				return true, nil
			}

			return gate(ctx, definition.Name)
		},
		call: func(ctx context.Context, arguments map[string]any) ([]map[string]any, error) {
			input, err := decodeInput[In](arguments)
			if err != nil {
				return nil, err
			}

			return definition.Handle(ctx, auth.User[U](ctx), input)
		},
	}
}

func validateTools(definitions []ResourceDefinition, tools []ToolDefinition) error {
	seen := map[string]bool{}
	for _, definition := range definitions {
		for _, each := range definition.tools(func(key string) string { return key }) {
			seen[each.name] = true
		}
	}
	for _, definition := range tools {
		name := definition.ToolName()
		if !toolNamePattern.MatchString(name) {
			return fmt.Errorf("panel: tool name %q must match %s", name, toolNamePattern)
		}
		if seen[name] {
			return fmt.Errorf("panel: two tools use the name %q", name)
		}
		if !definition.handled() {
			return fmt.Errorf("panel: tool %q has no Handle", name)
		}
		seen[name] = true
	}

	return nil
}

type inputField struct {
	name     string
	index    []int
	required bool
	schema   map[string]any
}

func inputFields(input reflect.Type) []inputField {
	fields := []inputField{}
	if input.Kind() != reflect.Struct {
		return fields
	}
	for index := range input.NumField() {
		field := input.Field(index)
		if !field.IsExported() {
			continue
		}
		name, options, _ := strings.Cut(field.Tag.Get("json"), ",")
		if name == "-" {
			continue
		}
		if name == "" {
			name = field.Name
		}
		schema := typeSchema(field.Type)
		if description := field.Tag.Get("panel"); description != "" {
			schema["description"] = description
		}
		optional := field.Type.Kind() == reflect.Pointer || strings.Contains(options, "omitempty")
		fields = append(fields, inputField{name: name, index: field.Index, required: !optional, schema: schema})
	}

	return fields
}

func typeSchema(kind reflect.Type) map[string]any {
	if kind.Kind() == reflect.Pointer {
		return typeSchema(kind.Elem())
	}
	if kind == reflect.TypeFor[date.Date]() {
		return map[string]any{"type": "string", "format": "date"}
	}
	switch kind.Kind() {
	case reflect.String:
		return map[string]any{"type": "string"}
	case reflect.Bool:
		return map[string]any{"type": "boolean"}
	case reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64,
		reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64:
		return map[string]any{"type": "integer"}
	case reflect.Float32, reflect.Float64:
		return map[string]any{"type": "number"}
	case reflect.Slice, reflect.Array:
		return map[string]any{"type": "array", "items": typeSchema(kind.Elem())}
	}

	return map[string]any{}
}

func inputSchema(input reflect.Type) map[string]any {
	properties := map[string]any{}
	required := []string{}
	for _, field := range inputFields(input) {
		properties[field.name] = field.schema
		if field.required {
			required = append(required, field.name)
		}
	}

	return objectSchema(properties, required)
}

func decodeInput[In any](arguments map[string]any) (In, error) {
	var input In
	target := reflect.ValueOf(&input).Elem()
	problems := map[string]any{}
	for _, field := range inputFields(target.Type()) {
		value, present := arguments[field.name]
		if !present || value == nil {
			if field.required {
				problems[field.name] = []string{fmt.Sprintf("The %s field is required.", field.name)}
			}
			continue
		}
		encoded, err := json.Marshal(value)
		if err != nil {
			return input, err
		}
		slot := target.FieldByIndex(field.index)
		if err := json.Unmarshal(encoded, slot.Addr().Interface()); err != nil {
			problems[field.name] = []string{fmt.Sprintf("The %s field is invalid.", field.name)}
		}
	}
	if len(problems) > 0 {
		return input, &toolFailure{message: "The given data was invalid.", errors: problems}
	}

	return input, nil
}
