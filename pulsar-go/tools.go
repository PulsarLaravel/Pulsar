package panel

import (
	"bytes"
	"context"
	"encoding/json"
)

type tool struct {
	name        string
	title       string
	description string
	schema      map[string]any
	readOnly    bool
	destructive bool
	listed      func(ctx context.Context) (bool, error)
	call        func(ctx context.Context, arguments map[string]any) ([]map[string]any, error)
}

func (p *Panel) toolRegistry() []tool {
	return nil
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
		listed = append(listed, map[string]any{
			"name":        each.name,
			"title":       each.title,
			"description": each.description,
			"inputSchema": each.schema,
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
		decoder := json.NewDecoder(bytes.NewReader(request.Arguments))
		decoder.UseNumber()
		if err := decoder.Decode(&arguments); err != nil {
			return nil, &rpcFailure{rpcInvalidParams, "Invalid params"}, nil
		}
	}
	for _, each := range p.toolRegistry() {
		if each.name != request.Name {
			continue
		}
		blocks, err := each.call(ctx, arguments)
		if err != nil {
			return nil, nil, err
		}

		return toolResult(blocks, false), nil, nil
	}

	return nil, &rpcFailure{rpcInvalidParams, "Unknown tool \"" + request.Name + "\"."}, nil
}

func toolResult(blocks []map[string]any, failed bool) map[string]any {
	encoded, _ := json.Marshal(blocks)

	return map[string]any{
		"content":           []map[string]any{{"type": "text", "text": string(encoded)}},
		"structuredContent": map[string]any{"blocks": blocks},
		"isError":           failed,
	}
}
