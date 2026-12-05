package panel

import (
	"bytes"
	"context"
	"encoding/json"
	"io"
	"net/http"
	"slices"

	"go.laravel.com/web"
)

const (
	rpcParseError     = -32700
	rpcInvalidRequest = -32600
	rpcMethodNotFound = -32601
	rpcInvalidParams  = -32602
	mcpMaxBody        = 1 << 20
	latestProtocol    = "2025-11-25"
	serverVersion     = "0.1.0"
)

var protocolVersions = []string{"2025-11-25", "2025-06-18", "2025-03-26"}

type rpcMessage struct {
	ID     json.RawMessage
	Method string
	Params json.RawMessage
}

type rpcFailure struct {
	code    int
	message string
}

func methodNotAllowed(*web.Request) *web.Response {
	return web.Abort(http.StatusMethodNotAllowed)
}

func rpcResult(id json.RawMessage, result any) *web.Response {
	return web.JSON(map[string]any{"jsonrpc": "2.0", "id": id, "result": result})
}

func rpcError(id json.RawMessage, status int, failure rpcFailure) *web.Response {
	if id == nil {
		id = json.RawMessage("null")
	}

	return web.JSON(map[string]any{
		"jsonrpc": "2.0",
		"id":      id,
		"error":   map[string]any{"code": failure.code, "message": failure.message},
	}).WithStatus(status)
}

func parseMessage(body []byte) (rpcMessage, bool, *rpcFailure) {
	decoder := json.NewDecoder(bytes.NewReader(body))
	decoder.UseNumber()
	var raw any
	if err := decoder.Decode(&raw); err != nil {
		return rpcMessage{}, false, &rpcFailure{rpcParseError, "Parse error"}
	}
	fields, ok := raw.(map[string]any)
	if !ok {
		return rpcMessage{}, false, &rpcFailure{rpcInvalidRequest, "Invalid Request"}
	}
	var envelope map[string]json.RawMessage
	if err := json.Unmarshal(body, &envelope); err != nil {
		return rpcMessage{}, false, &rpcFailure{rpcParseError, "Parse error"}
	}
	method, isText := fields["method"].(string)
	if fields["jsonrpc"] != "2.0" || !isText || method == "" {
		return rpcMessage{ID: envelope["id"]}, false, &rpcFailure{rpcInvalidRequest, "Invalid Request"}
	}
	id, hasID := envelope["id"]

	return rpcMessage{ID: id, Method: method, Params: envelope["params"]}, !hasID, nil
}

func (p *Panel) mcp(r *web.Request) *web.Response {
	body, err := io.ReadAll(io.LimitReader(r.Body, mcpMaxBody))
	if err != nil {
		return web.Fail(err)
	}
	message, notification, failure := parseMessage(body)
	if failure != nil {
		return rpcError(message.ID, http.StatusBadRequest, *failure)
	}
	if notification {
		return web.Text("").WithStatus(http.StatusAccepted)
	}
	result, failure, err := p.answer(r.Context(), message)
	if err != nil {
		return web.Fail(err)
	}
	if failure != nil {
		return rpcError(message.ID, http.StatusOK, *failure)
	}

	return rpcResult(message.ID, result)
}

func (p *Panel) answer(ctx context.Context, message rpcMessage) (any, *rpcFailure, error) {
	switch message.Method {
	case "initialize":
		return p.initialize(message.Params), nil, nil
	case "ping":
		return map[string]any{}, nil, nil
	case "tools/list":
		tools, err := p.listTools(ctx)

		return map[string]any{"tools": tools}, nil, err
	case "tools/call":
		return p.callTool(ctx, message.Params)
	}

	return nil, &rpcFailure{rpcMethodNotFound, "Method not found"}, nil
}

func (p *Panel) initialize(params json.RawMessage) map[string]any {
	var requested struct {
		ProtocolVersion string `json:"protocolVersion"`
	}
	_ = json.Unmarshal(params, &requested)
	version := latestProtocol
	if slices.Contains(protocolVersions, requested.ProtocolVersion) {
		version = requested.ProtocolVersion
	}

	return map[string]any{
		"protocolVersion": version,
		"capabilities":    map[string]any{"tools": map[string]any{"listChanged": false}},
		"serverInfo":      map[string]any{"name": p.options.Name, "version": serverVersion},
	}
}
