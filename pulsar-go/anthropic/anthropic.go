package anthropic

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"

	sdk "github.com/anthropics/anthropic-sdk-go/v2"
	"github.com/anthropics/anthropic-sdk-go/v2/option"
	"go.laravel.com/config"

	"panel.local/panel"
)

const (
	defaultModel    = "claude-opus-5-5"
	defaultEffort   = "medium"
	maxTokens       = 16000
	fallbackBeta    = "server-side-fallback-2026-07-01"
	providerSetting = "ADMIN_AI_PROVIDER"
)

type Config struct {
	APIKey  string
	Model   string
	Effort  string
	BaseURL string
}

type Provider struct {
	client sdk.Client
	model  string
	effort string
}

func New(settings Config) *Provider {
	options := []option.RequestOption{option.WithAPIKey(settings.APIKey)}
	if settings.BaseURL != "" {
		options = append(options, option.WithBaseURL(settings.BaseURL))
	}
	model := settings.Model
	if model == "" {
		model = defaultModel
	}
	effort := settings.Effort
	if effort == "" {
		effort = defaultEffort
	}

	return &Provider{client: sdk.NewClient(options...), model: model, effort: effort}
}

func FromValues(values map[string]string) panel.AIProvider {
	if strings.EqualFold(values[providerSetting], "none") || values["ANTHROPIC_API_KEY"] == "" {
		return nil
	}

	return New(Config{
		APIKey:  values["ANTHROPIC_API_KEY"],
		Model:   values["ADMIN_AI_MODEL"],
		Effort:  values["ADMIN_AI_EFFORT"],
		BaseURL: values["ANTHROPIC_BASE_URL"],
	})
}

func FromEnv(env *config.Env) panel.AIProvider {
	if env == nil {
		return nil
	}
	values := map[string]string{}
	for _, name := range []string{providerSetting, "ANTHROPIC_API_KEY", "ADMIN_AI_MODEL", "ADMIN_AI_EFFORT", "ANTHROPIC_BASE_URL"} {
		values[name] = env.String(name, "")
	}

	return FromValues(values)
}

func (provider *Provider) body(request panel.AIRequest) ([]byte, error) {
	tools := make([]map[string]any, 0, len(request.Tools))
	for _, tool := range request.Tools {
		streamed := map[string]any{"eager_input_streaming": true}
		for key, value := range tool {
			streamed[key] = value
		}
		tools = append(tools, streamed)
	}

	return json.Marshal(map[string]any{
		"model":         provider.model,
		"max_tokens":    maxTokens,
		"stream":        true,
		"system":        request.System,
		"tools":         tools,
		"messages":      request.Messages,
		"output_config": map[string]any{"effort": provider.effort},
		"fallbacks":     "default",
		"cache_control": map[string]any{"type": "ephemeral"},
	})
}

func (provider *Provider) Respond(ctx context.Context, request panel.AIRequest, text func(delta string)) (panel.AIResponse, error) {
	body, err := provider.body(request)
	if err != nil {
		return panel.AIResponse{}, err
	}
	stream := provider.client.Beta.Messages.NewStreaming(ctx, sdk.BetaMessageNewParams{},
		option.WithRequestBody("application/json", body),
		option.WithHeader("anthropic-beta", fallbackBeta),
	)
	defer stream.Close()
	built := newAccumulator()
	for stream.Next() {
		if err := built.add([]byte(stream.Current().RawJSON()), text); err != nil {
			return panel.AIResponse{}, err
		}
	}
	if err := stream.Err(); err != nil {
		return panel.AIResponse{}, err
	}

	return built.response()
}

type accumulator struct {
	blocks  []map[string]any
	partial map[int]*strings.Builder
	invalid []string
	stop    string
}

func newAccumulator() *accumulator {
	return &accumulator{partial: map[int]*strings.Builder{}}
}

func decode(raw []byte, into any) error {
	decoder := json.NewDecoder(bytes.NewReader(raw))
	decoder.UseNumber()

	return decoder.Decode(into)
}

func (built *accumulator) block(index int) (map[string]any, error) {
	if index < 0 || index >= len(built.blocks) {
		return nil, fmt.Errorf("anthropic: a delta for unknown block %d", index)
	}

	return built.blocks[index], nil
}

func (built *accumulator) add(raw []byte, text func(string)) error {
	var event struct {
		Type         string          `json:"type"`
		Index        int             `json:"index"`
		ContentBlock json.RawMessage `json:"content_block"`
		Delta        map[string]any  `json:"delta"`
		Error        map[string]any  `json:"error"`
	}
	if err := decode(raw, &event); err != nil {
		return err
	}
	switch event.Type {
	case "error":
		return fmt.Errorf("anthropic: %v", event.Error["message"])
	case "content_block_start":
		var block map[string]any
		if err := decode(event.ContentBlock, &block); err != nil {
			return err
		}
		for len(built.blocks) <= event.Index {
			built.blocks = append(built.blocks, nil)
		}
		built.blocks[event.Index] = block
	case "content_block_delta":
		return built.delta(event.Index, event.Delta, text)
	case "content_block_stop":
		return built.finish(event.Index)
	case "message_delta":
		if reason, ok := event.Delta["stop_reason"].(string); ok {
			built.stop = reason
		}
	}

	return nil
}

func (built *accumulator) delta(index int, delta map[string]any, text func(string)) error {
	block, err := built.block(index)
	if err != nil {
		return err
	}
	switch delta["type"] {
	case "text_delta":
		piece, _ := delta["text"].(string)
		existing, _ := block["text"].(string)
		block["text"] = existing + piece
		text(piece)
	case "thinking_delta":
		piece, _ := delta["thinking"].(string)
		existing, _ := block["thinking"].(string)
		block["thinking"] = existing + piece
	case "signature_delta":
		block["signature"] = delta["signature"]
	case "input_json_delta":
		piece, _ := delta["partial_json"].(string)
		if built.partial[index] == nil {
			built.partial[index] = &strings.Builder{}
		}
		built.partial[index].WriteString(piece)
	case "citations_delta":
		citations, _ := block["citations"].([]any)
		block["citations"] = append(citations, delta["citation"])
	}

	return nil
}

func (built *accumulator) finish(index int) error {
	block, err := built.block(index)
	if err != nil {
		return err
	}
	partial, streamed := built.partial[index]
	if !streamed || strings.TrimSpace(partial.String()) == "" {
		return nil
	}
	var input map[string]any
	if err := decode([]byte(partial.String()), &input); err != nil || input == nil {
		block["input"] = map[string]any{}
		if id, ok := block["id"].(string); ok {
			built.invalid = append(built.invalid, id)
		}

		return nil
	}
	block["input"] = input

	return nil
}

func (built *accumulator) response() (panel.AIResponse, error) {
	if built.stop == "" {
		return panel.AIResponse{}, errors.New("anthropic: the stream ended without a stop reason")
	}
	content := make([]json.RawMessage, 0, len(built.blocks))
	for _, block := range built.blocks {
		if block == nil {
			continue
		}
		encoded, err := json.Marshal(block)
		if err != nil {
			return panel.AIResponse{}, err
		}
		content = append(content, encoded)
	}

	return panel.AIResponse{Content: content, StopReason: built.stop, Invalid: built.invalid}, nil
}
