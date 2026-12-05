package panel

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"net/http"
	"strings"

	"go.laravel.com/web"
)

type tool struct {
	name        string
	title       string
	description string
	schema      func(ctx context.Context) (map[string]any, error)
	readOnly    bool
	destructive bool
	listed      func(ctx context.Context) (bool, error)
	call        func(ctx context.Context, arguments map[string]any) ([]map[string]any, error)
	features    []string
}

type toolCallKey struct{}

type toolCall struct {
	source       string
	name         string
	conversation int64
}

func ToolConversation(ctx context.Context) int64 {
	call, _ := ctx.Value(toolCallKey{}).(toolCall)

	return call.conversation
}

func ToolCall(ctx context.Context) (string, string) {
	call, _ := ctx.Value(toolCallKey{}).(toolCall)

	return call.source, call.name
}

type toolFailure struct {
	message string
	errors  map[string]any
}

func (failure *toolFailure) Error() string {
	return failure.message
}

func invalidArguments(field, message string) *toolFailure {
	return &toolFailure{message: "The given data was invalid.", errors: map[string]any{field: []string{message}}}
}

func unauthorizedTool() *toolFailure {
	return &toolFailure{message: "This action is unauthorized.", errors: map[string]any{}}
}

func (p *Panel) toolRegistry() []tool {
	tools := []tool{}
	for _, definition := range p.options.Resources {
		tools = append(tools, definition.tools(p.singularOf)...)
	}
	for _, definition := range p.options.Tools {
		tools = append(tools, definition.entry())
	}

	return tools
}

func (p *Panel) singularOf(key string) string {
	definition, found := p.registry[key]
	if !found {
		return key
	}

	return strings.ToLower(definition.singularLabel())
}

func (p *Panel) listTools(ctx context.Context) ([]map[string]any, error) {
	listed := []map[string]any{}
	for _, each := range p.toolRegistry() {
		allowed, err := each.listed(ctx)
		if err != nil {
			return nil, err
		}
		if !allowed {
			continue
		}
		schema, err := each.schema(ctx)
		if err != nil {
			return nil, err
		}
		listed = append(listed, map[string]any{
			"name":        each.name,
			"title":       each.title,
			"description": each.description,
			"inputSchema": schema,
			"annotations": map[string]any{"readOnlyHint": each.readOnly, "destructiveHint": each.destructive},
		})
	}

	return listed, nil
}

func (p *Panel) callTool(ctx context.Context, params json.RawMessage) (any, *rpcFailure, error) {
	var request struct {
		Name      string          `json:"name"`
		Arguments json.RawMessage `json:"arguments"`
	}
	if err := json.Unmarshal(params, &request); err != nil {
		return nil, &rpcFailure{rpcInvalidParams, "Invalid params"}, nil
	}
	arguments := map[string]any{}
	if len(request.Arguments) > 0 && string(request.Arguments) != "null" {
		if err := json.Unmarshal(request.Arguments, &arguments); err != nil {
			return nil, &rpcFailure{rpcInvalidParams, "Invalid params"}, nil
		}
	}
	for _, each := range p.toolRegistry() {
		if each.name != request.Name {
			continue
		}
		result, err := runTool(context.WithValue(ctx, toolCallKey{}, toolCall{source: "mcp", name: each.name}), each, arguments)

		return result, nil, err
	}

	return nil, &rpcFailure{rpcInvalidParams, "Unknown tool \"" + request.Name + "\"."}, nil
}

func runTool(ctx context.Context, each tool, arguments map[string]any) (map[string]any, error) {
	blocks, failed, err := executeTool(ctx, each, arguments)
	if err != nil {
		return nil, err
	}

	return toolResult(blocks, failed), nil
}

func executeTool(ctx context.Context, each tool, arguments map[string]any) ([]map[string]any, bool, error) {
	allowed, err := each.listed(ctx)
	if err != nil {
		return nil, false, err
	}
	if !allowed {
		return failureBlocks(unauthorizedTool()), true, nil
	}
	blocks, err := each.call(ctx, arguments)
	var failure *toolFailure
	if errors.As(err, &failure) {
		return failureBlocks(failure), true, nil
	}
	if err != nil {
		return nil, false, err
	}

	return blocks, false, nil
}

func failureBlocks(failure *toolFailure) []map[string]any {
	return []map[string]any{{"type": "error", "message": failure.message, "errors": failure.errors}}
}

func toolResult(blocks []map[string]any, failed bool) map[string]any {
	encoded, _ := json.Marshal(blocks)

	return map[string]any{
		"content":           []map[string]any{{"type": "text", "text": string(encoded)}},
		"structuredContent": map[string]any{"blocks": blocks},
		"isError":           failed,
	}
}

func toolErrorOf(err error, singular string, id int64) error {
	var invalid *web.InputError
	if errors.As(err, &invalid) {
		fields := map[string]any{}
		for _, field := range invalid.Fields {
			fields[field.Field] = field.Messages
		}

		return &toolFailure{message: "The given data was invalid.", errors: fields}
	}
	switch web.StatusOf(err) {
	case http.StatusForbidden:
		return unauthorizedTool()
	case http.StatusNotFound:
		return &toolFailure{message: fmt.Sprintf("No %s has the id %d.", singular, id), errors: map[string]any{}}
	}

	return err
}

func toolName(key string) string {
	return strings.ReplaceAll(key, "-", "_")
}

func withArticle(word string) string {
	if word != "" && strings.ContainsRune("aeiou", rune(word[0])) {
		return "an " + word
	}

	return "a " + word
}

func wholeArgument(arguments map[string]any, name string) (int64, bool, error) {
	value, present := arguments[name]
	if !present || value == nil {
		return 0, false, nil
	}
	number, ok := value.(float64)
	if !ok || number != math.Trunc(number) || math.Abs(number) > 1<<53 {
		return 0, true, invalidArguments(name, fmt.Sprintf("The %s field must be a whole number.", name))
	}

	return int64(number), true, nil
}

func requiredID(arguments map[string]any) (int64, error) {
	id, present, err := wholeArgument(arguments, "id")
	if err != nil {
		return 0, err
	}
	if !present {
		return 0, invalidArguments("id", "The id field is required.")
	}

	return id, nil
}

func objectSchema(properties map[string]any, required []string) map[string]any {
	return map[string]any{
		"type":                 "object",
		"properties":           properties,
		"required":             required,
		"additionalProperties": false,
	}
}

func fieldSchema(ctx context.Context, field Field, singular func(key string) string) (map[string]any, bool, error) {
	if field.translatable() {
		return translationsSchema(ctx, field, singular)
	}
	schema := map[string]any{"description": field.label}
	switch field.component {
	case "text", "markdown":
		schema["type"] = "string"
		if field.max != nil {
			schema["maxLength"] = *field.max
		}
		if field.min != nil {
			schema["minLength"] = *field.min
		}
	case "url":
		schema["type"] = "string"
		schema["format"] = "uri"
		if field.max != nil {
			schema["maxLength"] = *field.max
		}
	case "color":
		schema["type"] = "string"
		schema["pattern"] = "^#[0-9a-fA-F]{6}$"
	case "number":
		schema["type"] = "integer"
		if field.min != nil {
			schema["minimum"] = *field.min
		}
		if field.max != nil {
			schema["maximum"] = *field.max
		}
	case "decimal":
		schema["type"] = "string"
		schema["pattern"] = "^-?[0-9]+(\\.[0-9]+)?$"
	case "date":
		schema["type"] = "string"
		schema["format"] = "date"
	case "select":
		schema["type"] = "string"
		if field.options == nil {
			break
		}
		options, err := field.options(ctx)
		if err != nil {
			return nil, false, err
		}
		values := make([]any, 0, len(options))
		for _, option := range options {
			values = append(values, option.Value)
		}
		schema["enum"] = values
	case "belongs_to":
		schema["type"] = "integer"
		schema["description"] = "The id of " + withArticle(singular(field.related)) + "."
	case "tags", "checklist":
		schema["type"] = "array"
		schema["items"] = map[string]any{"type": "string"}
	default:
		return nil, false, nil
	}

	return schema, true, nil
}

func translationsSchema(ctx context.Context, field Field, singular func(key string) string) (map[string]any, bool, error) {
	one := field
	one.translate = nil
	inner, included, err := fieldSchema(ctx, one, singular)
	if err != nil || !included {
		return nil, included, err
	}
	properties := make(map[string]any, len(field.locales))
	for _, locale := range field.locales {
		properties[locale] = inner
	}

	return map[string]any{
		"description":          field.label,
		"type":                 "object",
		"properties":           properties,
		"additionalProperties": false,
	}, true, nil
}

func fieldProperties(ctx context.Context, fields []Field, singular func(key string) string) (map[string]any, []string, error) {
	properties := map[string]any{}
	required := []string{}
	for _, field := range fields {
		if !field.editable() {
			continue
		}
		schema, included, err := fieldSchema(ctx, field, singular)
		if err != nil {
			return nil, nil, err
		}
		if !included {
			continue
		}
		properties[field.attribute] = schema
		if field.required {
			required = append(required, field.attribute)
		}
	}

	return properties, required, nil
}
