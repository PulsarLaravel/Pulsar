package panel

import (
	"context"
	"fmt"
	"net/url"
	"strings"

	"go.laravel.com/auth"
	"go.laravel.com/model"
	"go.laravel.com/pagination"
)

func (res Resource[M, U]) tools(singular func(key string) string) []tool {
	prefix := toolName(res.Key)
	one := strings.ToLower(res.Name)
	many := strings.ToLower(res.Label)
	viewable := func(ctx context.Context) (bool, error) { return res.listed(ctx) }
	idSchema := func(context.Context) (map[string]any, error) {
		return objectSchema(map[string]any{"id": map[string]any{"type": "integer", "minimum": 1, "description": "The " + one + "'s id."}}, []string{"id"}), nil
	}

	tools := []tool{
		{
			name:        prefix + "_search",
			title:       "Search " + many,
			description: "Search " + many + ", 25 at a time, newest first.",
			schema:      res.searchSchema,
			readOnly:    true,
			listed:      viewable,
			call:        res.searchTool,
			features:    []string{res.Key},
		},
		{
			name:        prefix + "_get",
			title:       "Get " + withArticle(one),
			description: "Get one " + one + " by its id.",
			schema:      idSchema,
			readOnly:    true,
			listed:      viewable,
			call:        res.getTool,
			features:    []string{res.Key},
		},
		{
			name:        prefix + "_create",
			title:       "Create " + withArticle(one),
			description: res.createDescription(one),
			schema: func(ctx context.Context) (map[string]any, error) {
				properties, required, err := fieldProperties(ctx, res.Fields, singular)
				if err != nil {
					return nil, err
				}

				return objectSchema(properties, required), nil
			},
			listed:   res.creatable,
			call:     res.createTool,
			features: []string{res.Key},
		},
		{
			name:        prefix + "_update",
			title:       "Update " + withArticle(one),
			description: "Update " + withArticle(one) + " by its id. Only the fields you give change.",
			schema: func(ctx context.Context) (map[string]any, error) {
				properties, _, err := fieldProperties(ctx, res.Fields, singular)
				if err != nil {
					return nil, err
				}
				properties["id"] = map[string]any{"type": "integer", "minimum": 1, "description": "The " + one + "'s id."}

				return objectSchema(properties, []string{"id"}), nil
			},
			listed:   viewable,
			call:     res.updateTool,
			features: []string{res.Key},
		},
		{
			name:        prefix + "_delete",
			title:       "Delete " + withArticle(one),
			description: "Delete " + withArticle(one) + " by its id.",
			schema:      idSchema,
			destructive: true,
			listed:      viewable,
			call:        res.deleteTool,
			features:    []string{res.Key},
		},
	}
	for _, action := range res.Actions {
		tools = append(tools, res.actionTool(action, prefix, many, singular))
	}

	return tools
}

func (res Resource[M, U]) createDescription(one string) string {
	required := []string{}
	for _, field := range res.Fields {
		if !field.editable() || !field.required {
			continue
		}
		if _, included, _ := fieldSchema(context.Background(), Field{component: field.component}, func(string) string { return "" }); included {
			required = append(required, field.attribute)
		}
	}
	description := "Create " + withArticle(one) + "."
	if len(required) == 0 {
		return description
	}

	return description + " Required: " + strings.Join(required, ", ") + "."
}

func (res Resource[M, U]) creatable(ctx context.Context) (bool, error) {
	if res.Policy.Create == nil {
		return false, nil
	}

	return auth.Can(ctx, res.Policy.Create)
}

func (res Resource[M, U]) searchSchema(ctx context.Context) (map[string]any, error) {
	_, descriptors, err := res.filtered(ctx, model.Query[M](), url.Values{})
	if err != nil {
		return nil, err
	}
	filters := map[string]any{}
	for _, descriptor := range descriptors {
		key := descriptor["key"].(string)
		label := descriptor["label"].(string)
		if descriptor["kind"] == "date_range" {
			filters[key+"_from"] = map[string]any{"type": "string", "format": "date", "description": label + " from"}
			filters[key+"_to"] = map[string]any{"type": "string", "format": "date", "description": label + " to"}
			continue
		}
		filters[key] = map[string]any{"type": "string", "description": label}
	}
	filterSchema := objectSchema(filters, []string{})
	filterSchema["description"] = "Filter values, as the list page takes them."

	return objectSchema(map[string]any{
		"search":  map[string]any{"type": "string", "description": "Text to match against the searchable fields."},
		"page":    map[string]any{"type": "integer", "minimum": 1, "description": "The page to show, 25 per page."},
		"filters": filterSchema,
	}, []string{}), nil
}

func (res Resource[M, U]) searchTool(ctx context.Context, arguments map[string]any) ([]map[string]any, error) {
	search, isText := arguments["search"].(string)
	if _, present := arguments["search"]; present && !isText && arguments["search"] != nil {
		return nil, invalidArguments("search", "The search field must be a string.")
	}
	page, present, err := wholeArgument(arguments, "page")
	if err != nil {
		return nil, err
	}
	if !present {
		page = 1
	}
	if page < 1 {
		return nil, invalidArguments("page", "The page field must be at least 1.")
	}
	params := url.Values{}
	if raw, present := arguments["filters"]; present && raw != nil {
		filters, isObject := raw.(map[string]any)
		if !isObject {
			return nil, invalidArguments("filters", "The filters field must be an object.")
		}
		for name, value := range filters {
			text, isText := value.(string)
			if !isText {
				return nil, invalidArguments("filters."+name, fmt.Sprintf("The filters.%s field must be a string.", name))
			}
			params.Set("filter_"+name, text)
		}
	}

	if err := authorizeAbility(ctx, res.Policy.ViewAny); err != nil {
		return nil, toolErrorOf(err, strings.ToLower(res.Name), 0)
	}
	query, err := res.scoped(ctx)
	if err != nil {
		return nil, err
	}
	query, _, err = res.filtered(ctx, query, params)
	if err != nil {
		return nil, err
	}
	paginator, err := sorted(res.searched(ctx, query, search), sortOf(nil, "", "", res.OrderBy)).Paginate(ctx, pagination.Page{Number: int(page), Size: indexPerPage})
	if err != nil {
		return nil, err
	}
	records := paginator.Items()
	rows, err := res.rows(ctx, records)
	if err != nil {
		return nil, err
	}
	listed := make([]map[string]any, 0, len(rows))
	for index, row := range rows {
		listed = append(listed, map[string]any{"id": row["id"], "title": res.title(records[index]), "values": row["values"]})
	}

	return []map[string]any{{
		"type":      "records",
		"resource":  res.Key,
		"records":   listed,
		"page":      paginator.CurrentPage(),
		"per_page":  paginator.PerPage(),
		"total":     paginator.Total(),
		"last_page": paginator.LastPage(),
	}}, nil
}

func (res Resource[M, U]) recordBlock(ctx context.Context, id int64) (map[string]any, error) {
	props, _, err := res.show(ctx, id, firstRelationPages)
	if err != nil {
		return nil, toolErrorOf(err, strings.ToLower(res.Name), id)
	}
	record := props["record"].(map[string]any)

	return map[string]any{"type": "record", "resource": res.Key, "id": record["id"], "title": record["title"], "values": record["values"]}, nil
}

func (res Resource[M, U]) getTool(ctx context.Context, arguments map[string]any) ([]map[string]any, error) {
	id, err := requiredID(arguments)
	if err != nil {
		return nil, err
	}
	block, err := res.recordBlock(ctx, id)
	if err != nil {
		return nil, err
	}

	return []map[string]any{block}, nil
}

func (res Resource[M, U]) createTool(ctx context.Context, arguments map[string]any) ([]map[string]any, error) {
	one := strings.ToLower(res.Name)
	id, err := res.store(ctx, arguments)
	if err != nil {
		return nil, toolErrorOf(err, one, 0)
	}
	created := map[string]any{"type": "text", "text": fmt.Sprintf("Created %s #%d.", one, id)}
	block, err := res.recordBlock(ctx, id)
	if err != nil {
		return []map[string]any{created}, nil
	}

	return []map[string]any{created, block}, nil
}

func (res Resource[M, U]) updateTool(ctx context.Context, arguments map[string]any) ([]map[string]any, error) {
	one := strings.ToLower(res.Name)
	id, err := requiredID(arguments)
	if err != nil {
		return nil, err
	}
	values := map[string]any{}
	for name, value := range arguments {
		if name != "id" {
			values[name] = value
		}
	}
	if err := res.replace(ctx, id, values); err != nil {
		return nil, toolErrorOf(err, one, id)
	}
	saved := map[string]any{"type": "text", "text": fmt.Sprintf("Saved %s #%d.", one, id)}
	block, err := res.recordBlock(ctx, id)
	if err != nil {
		return []map[string]any{saved}, nil
	}

	return []map[string]any{saved, block}, nil
}

func (res Resource[M, U]) deleteTool(ctx context.Context, arguments map[string]any) ([]map[string]any, error) {
	one := strings.ToLower(res.Name)
	id, err := requiredID(arguments)
	if err != nil {
		return nil, err
	}
	if err := res.remove(ctx, id); err != nil {
		return nil, toolErrorOf(err, one, id)
	}

	return []map[string]any{{"type": "text", "text": fmt.Sprintf("Deleted %s #%d.", one, id)}}, nil
}

func (res Resource[M, U]) actionTool(action Action[M, U], prefix, many string, singular func(key string) string) tool {
	return tool{
		name:        prefix + "_" + toolName(action.Key),
		title:       action.Label,
		description: fmt.Sprintf("Run %q on %s by their ids.", action.Label, many),
		schema: func(ctx context.Context) (map[string]any, error) {
			properties, required, err := fieldProperties(ctx, action.Fields, singular)
			if err != nil {
				return nil, err
			}
			properties["ids"] = map[string]any{
				"type":        "array",
				"items":       map[string]any{"type": "integer", "minimum": 1},
				"minItems":    1,
				"description": "The ids of the " + many + " to run it on.",
			}

			return objectSchema(properties, append([]string{"ids"}, required...)), nil
		},
		destructive: action.Destructive,
		features:    []string{res.Key},
		listed: func(ctx context.Context) (bool, error) {
			allowed, err := res.listed(ctx)
			if err != nil || !allowed {
				return false, err
			}

			return actionGated(ctx, res.Key, action.Key)
		},
		call: func(ctx context.Context, arguments map[string]any) ([]map[string]any, error) {
			outcome, _, err := res.runAction(ctx, action.Key, arguments)
			if err != nil {
				return nil, toolErrorOf(err, strings.ToLower(res.Name), 0)
			}

			return []map[string]any{{"type": "text", "text": outcome.toast}}, nil
		},
	}
}

func firstRelationPages(string) relationQuery {
	return relationQuery{page: pagination.Page{Number: 1, Size: relationPerPage}}
}

func (res Resource[M, U]) recordTitle(ctx context.Context, id int64) (string, bool, error) {
	record, err := res.find(ctx, auth.User[U](ctx), id)
	if err != nil {
		return "", false, nil
	}
	visible, err := res.allows(ctx, res.Policy.View, &record)
	if err != nil || !visible {
		return "", false, err
	}

	return res.title(record), true, nil
}
