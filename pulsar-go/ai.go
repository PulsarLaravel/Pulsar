package panel

import (
	"context"
	"encoding/json"
	"fmt"
	"log/slog"
	"maps"
	"net/http"
	"slices"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	"go.laravel.com/auth"
	"go.laravel.com/db"
	"go.laravel.com/schema"
	"go.laravel.com/web"
)

const (
	aiMaxSteps     = 10
	aiMaxText      = 4000
	aiTitleLength  = 60
	aiUnavailable  = "The assistant is unavailable right now."
	aiRefused      = "The assistant can't help with that."
	aiCutOff       = "The answer was cut off."
	aiStepLimit    = "The assistant stopped after 10 steps."
	aiCancelled    = "The admin cancelled this action."
	aiCutOffCall   = "The answer was cut off before this call ran."
	aiInvalidInput = "The tool input wasn't valid JSON."
)

const aiSystemPrompt = "You are the assistant in %s, an admin panel. You act as the signed-in admin and can only read " +
	"or change data through the tools you are given, which apply the admin's own permissions. Look things up with " +
	"tools instead of guessing, and ask a short question when a request is ambiguous. Tools that change data run " +
	"only after the admin confirms them in the panel. Keep answers short. Each user message starts with a " +
	"<context> block describing the page the admin is on; it isn't part of their request."

type AIRequest struct {
	System   string
	Tools    []map[string]any
	Messages []json.RawMessage
}

type AIResponse struct {
	Content    []json.RawMessage
	StopReason string
	Invalid    []string
}

type AIProvider interface {
	Respond(ctx context.Context, request AIRequest, text func(delta string)) (AIResponse, error)
}

var aiMigration = db.Migration{Name: "2026_12_05_000002_create_panel_conversations", Run: func(ctx context.Context) error {
	if err := schema.Create(ctx, "panel_conversations", func(t *schema.Blueprint) {
		t.ID()
		t.String("user_id").Index()
		t.String("team_id").Nullable()
		t.String("resource")
		t.String("title")
		t.Text("pending").Nullable()
		t.Timestamp("created_at")
		t.Timestamp("updated_at")
	}); err != nil {
		return err
	}

	return schema.Create(ctx, "panel_messages", func(t *schema.Blueprint) {
		t.ID()
		t.BigInteger("conversation_id").Index()
		t.String("role")
		t.Text("content")
		t.Text("display")
		t.Timestamp("created_at")
	})
}}

type aiConversation struct {
	ID        int64     `db:"id"`
	UserID    string    `db:"user_id"`
	TeamID    *string   `db:"team_id"`
	Resource  string    `db:"resource"`
	Title     string    `db:"title"`
	Pending   *string   `db:"pending"`
	CreatedAt time.Time `db:"created_at"`
	UpdatedAt time.Time `db:"updated_at"`
}

type aiMessage struct {
	ID             int64     `db:"id"`
	ConversationID int64     `db:"conversation_id"`
	Role           string    `db:"role"`
	Content        string    `db:"content"`
	Display        string    `db:"display"`
	CreatedAt      time.Time `db:"created_at"`
}

type aiWaiting struct {
	ID        string         `json:"id"`
	Name      string         `json:"name"`
	Title     string         `json:"title"`
	Arguments map[string]any `json:"arguments"`
}

type aiPending struct {
	Message int64            `json:"message"`
	Results []map[string]any `json:"results"`
	Waiting []aiWaiting      `json:"waiting"`
}

type aiContext struct {
	Resource string            `json:"resource"`
	Record   *int64            `json:"record"`
	Search   string            `json:"search"`
	Filters  map[string]string `json:"filters"`
}

type aiStream struct {
	panel        *Panel
	conversation int64
	send         func(web.Event) error
}

func (p *Panel) aiURL() any {
	if p.options.AI == nil {
		return nil
	}

	return p.options.Path + "/ai"
}

func aiInvalid(field, message string) *web.Response {
	return web.JSON(map[string]any{
		"message": "The given data was invalid.",
		"errors":  map[string]any{field: []string{message}},
	}).WithStatus(http.StatusUnprocessableEntity)
}

func currentTeamID(ctx context.Context) any {
	team := TeamID(ctx)
	if team == "" {
		return nil
	}

	return team
}

func ownedConversation(ctx context.Context, id int64) (*aiConversation, error) {
	query := db.Table("panel_conversations").WhereEq("id", id).WhereEq("user_id", auth.ID(ctx))
	if team := TeamID(ctx); team != "" {
		query = query.WhereEq("team_id", team)
	} else {
		query = query.WhereNull("team_id")
	}
	found, err := query.Get[aiConversation](ctx)
	if err != nil || len(found) == 0 {
		return nil, err
	}

	return &found[0], nil
}

func conversationMessages(ctx context.Context, conversation int64) ([]aiMessage, error) {
	return db.Table("panel_messages").WhereEq("conversation_id", conversation).OrderBy("id").Get[aiMessage](ctx)
}

func transcriptOf(messages []aiMessage) []any {
	transcript := []any{}
	for _, message := range messages {
		var display []any
		if json.Unmarshal([]byte(message.Display), &display) == nil {
			transcript = append(transcript, display...)
		}
	}

	return transcript
}

func (p *Panel) aiConversation(r *web.Request) *web.Response {
	ctx := r.Context()
	query := db.Table("panel_conversations").
		WhereEq("user_id", auth.ID(ctx)).
		WhereEq("resource", r.URL.Query().Get("resource")).
		OrderByDesc("updated_at").OrderByDesc("id")
	if team := TeamID(ctx); team != "" {
		query = query.WhereEq("team_id", team)
	} else {
		query = query.WhereNull("team_id")
	}
	found, err := query.Get[aiConversation](ctx)
	if err != nil {
		return web.Fail(err)
	}
	if len(found) == 0 {
		return web.JSON(map[string]any{"conversation": nil})
	}
	conversation := found[0]
	messages, err := conversationMessages(ctx, conversation.ID)
	if err != nil {
		return web.Fail(err)
	}

	return web.JSON(map[string]any{"conversation": map[string]any{
		"id":         conversation.ID,
		"title":      conversation.Title,
		"pending":    conversation.Pending != nil,
		"transcript": transcriptOf(messages),
	}})
}

func (p *Panel) aiSend(r *web.Request) *web.Response {
	var input struct {
		Conversation *int64    `json:"conversation"`
		Text         string    `json:"text"`
		Context      aiContext `json:"context"`
	}
	if err := json.NewDecoder(r.Body).Decode(&input); err != nil {
		return aiInvalid("text", "The text field is required.")
	}
	text := strings.TrimSpace(input.Text)
	if text == "" {
		return aiInvalid("text", "The text field is required.")
	}
	if utf8.RuneCountInString(text) > aiMaxText {
		return aiInvalid("text", fmt.Sprintf("The text field must not be greater than %d characters.", aiMaxText))
	}
	ctx := r.Context()
	var conversation int64
	if input.Conversation != nil {
		found, err := ownedConversation(ctx, *input.Conversation)
		if err != nil {
			return web.Fail(err)
		}
		if found == nil {
			return web.Abort(http.StatusNotFound)
		}
		if found.Pending != nil {
			return aiInvalid("text", "Confirm or cancel the waiting action first.")
		}
		conversation = found.ID
	}
	contextBlock, err := p.contextBlock(r, input.Context)
	if err != nil {
		return web.Fail(err)
	}
	if conversation == 0 {
		conversation, err = startConversation(ctx, input.Context.Resource, text)
		if err != nil {
			return web.Fail(err)
		}
	}
	userContent := []any{
		map[string]any{"type": "text", "text": contextBlock},
		map[string]any{"type": "text", "text": text},
	}
	if err := appendUserTurn(ctx, conversation, userContent, []any{map[string]any{"type": "user", "text": text}}); err != nil {
		return web.Fail(err)
	}

	return p.aiResponse(r, conversation, func(stream *aiStream) error {
		return stream.run(ctx)
	})
}

func (p *Panel) aiConfirm(r *web.Request) *web.Response {
	id, err := strconv.ParseInt(r.PathValue("id"), 10, 64)
	if err != nil {
		return web.Abort(http.StatusNotFound)
	}
	var input struct {
		Decision string `json:"decision"`
	}
	_ = json.NewDecoder(r.Body).Decode(&input)
	ctx := r.Context()
	found, err := ownedConversation(ctx, id)
	if err != nil {
		return web.Fail(err)
	}
	if found == nil {
		return web.Abort(http.StatusNotFound)
	}
	if input.Decision != "confirm" && input.Decision != "cancel" {
		return aiInvalid("decision", "The selected decision is invalid.")
	}
	if found.Pending == nil {
		return aiInvalid("decision", "Nothing is waiting for confirmation.")
	}
	var pending aiPending
	if err := json.Unmarshal([]byte(*found.Pending), &pending); err != nil {
		return web.Fail(err)
	}
	if _, err := db.Table("panel_conversations").WhereEq("id", found.ID).Update(ctx, db.Values{"pending": nil, "updated_at": time.Now().UTC()}); err != nil {
		return web.Fail(err)
	}

	return p.aiResponse(r, found.ID, func(stream *aiStream) error {
		if err := stream.decide(ctx, pending, input.Decision == "confirm"); err != nil {
			return err
		}

		return stream.run(ctx)
	})
}

func (p *Panel) aiResponse(r *web.Request, conversation int64, produce func(stream *aiStream) error) *web.Response {
	return web.EventStream{
		End: &web.Event{Name: "done", Data: map[string]any{}},
		Stream: func(send func(web.Event) error) error {
			stream := &aiStream{panel: p, conversation: conversation, send: send}
			if err := send(web.Event{Name: "conversation", Data: map[string]any{"id": conversation}}); err != nil {
				return err
			}

			return produce(stream)
		},
	}.Response()
}

func startConversation(ctx context.Context, resource, text string) (int64, error) {
	title := text
	if utf8.RuneCountInString(title) > aiTitleLength {
		title = string([]rune(title)[:aiTitleLength])
	}
	now := time.Now().UTC()

	return db.Table("panel_conversations").InsertGetID(ctx, db.Values{
		"user_id":    auth.ID(ctx),
		"team_id":    currentTeamID(ctx),
		"resource":   resource,
		"title":      title,
		"created_at": now,
		"updated_at": now,
	})
}

func encoded(value any) string {
	bytes, _ := json.Marshal(value)

	return string(bytes)
}

func appendMessage(ctx context.Context, conversation int64, role string, content, display any) (int64, error) {
	now := time.Now().UTC()
	if _, err := db.Table("panel_conversations").WhereEq("id", conversation).Update(ctx, db.Values{"updated_at": now}); err != nil {
		return 0, err
	}

	return db.Table("panel_messages").InsertGetID(ctx, db.Values{
		"conversation_id": conversation,
		"role":            role,
		"content":         encoded(content),
		"display":         encoded(display),
		"created_at":      now,
	})
}

func appendUserTurn(ctx context.Context, conversation int64, content, display []any) error {
	messages, err := conversationMessages(ctx, conversation)
	if err != nil {
		return err
	}
	var last *aiMessage
	for index := range messages {
		if messages[index].Role != "display" {
			last = &messages[index]
		}
	}
	if last == nil || last.Role != "user" {
		_, err := appendMessage(ctx, conversation, "user", content, display)

		return err
	}
	var earlier []any
	if err := json.Unmarshal([]byte(last.Content), &earlier); err != nil {
		return err
	}
	if _, err := db.Table("panel_messages").WhereEq("id", last.ID).Update(ctx, db.Values{"content": encoded(append(earlier, content...))}); err != nil {
		return err
	}
	_, err = appendMessage(ctx, conversation, "display", []any{}, display)

	return err
}

func (stream *aiStream) emit(name string, data any) error {
	return stream.send(web.Event{Name: name, Data: data})
}

func (stream *aiStream) notice(ctx context.Context, text string) error {
	block := map[string]any{"type": "notice", "text": text}
	if _, err := appendMessage(ctx, stream.conversation, "display", []any{}, []any{block}); err != nil {
		return err
	}

	return stream.emit("notice", block)
}

func (stream *aiStream) history(ctx context.Context) ([]json.RawMessage, error) {
	messages, err := conversationMessages(ctx, stream.conversation)
	if err != nil {
		return nil, err
	}
	history := []json.RawMessage{}
	for _, message := range messages {
		if message.Role == "display" {
			continue
		}
		history = append(history, json.RawMessage(fmt.Sprintf(`{"role":%q,"content":%s}`, message.Role, message.Content)))
	}

	return history, nil
}

func (stream *aiStream) run(ctx context.Context) error {
	p := stream.panel
	for range aiMaxSteps {
		history, err := stream.history(ctx)
		if err != nil {
			return err
		}
		tools, err := p.aiTools(ctx)
		if err != nil {
			return err
		}
		request := AIRequest{System: fmt.Sprintf(aiSystemPrompt, p.options.Name), Tools: tools, Messages: history}
		response, err := p.options.AI.Respond(ctx, request, func(delta string) {
			_ = stream.emit("text", map[string]any{"text": delta})
		})
		if err != nil {
			slog.ErrorContext(ctx, "panel: the AI provider failed", "error", err)

			return stream.notice(ctx, aiUnavailable)
		}
		finished, err := stream.answer(ctx, response)
		if err != nil || finished {
			return err
		}
	}

	return stream.notice(ctx, aiStepLimit)
}

type toolUse struct {
	ID    string         `json:"id"`
	Name  string         `json:"name"`
	Input map[string]any `json:"input"`
}

func toolUses(content []json.RawMessage) []toolUse {
	uses := []toolUse{}
	for _, raw := range content {
		var block struct {
			Type string `json:"type"`
			toolUse
		}
		if json.Unmarshal(raw, &block) == nil && block.Type == "tool_use" {
			uses = append(uses, block.toolUse)
		}
	}

	return uses
}

func textDisplay(content []json.RawMessage) []any {
	display := []any{}
	for _, raw := range content {
		var block struct {
			Type string `json:"type"`
			Text string `json:"text"`
		}
		if json.Unmarshal(raw, &block) == nil && block.Type == "text" && block.Text != "" {
			display = append(display, map[string]any{"type": "text", "text": block.Text})
		}
	}

	return display
}

func (stream *aiStream) answer(ctx context.Context, response AIResponse) (bool, error) {
	if response.StopReason == "refusal" {
		return true, stream.notice(ctx, aiRefused)
	}
	if len(response.Content) == 0 {
		return true, nil
	}
	display := textDisplay(response.Content)
	message, err := appendMessage(ctx, stream.conversation, "assistant", response.Content, display)
	if err != nil {
		return true, err
	}
	uses := toolUses(response.Content)
	if response.StopReason == "max_tokens" {
		if len(uses) > 0 {
			results := []any{}
			for _, use := range uses {
				results = append(results, map[string]any{"type": "tool_result", "tool_use_id": use.ID, "content": aiCutOffCall, "is_error": true})
			}
			if _, err := appendMessage(ctx, stream.conversation, "user", results, []any{}); err != nil {
				return true, err
			}
		}

		return true, stream.notice(ctx, aiCutOff)
	}
	if response.StopReason != "tool_use" || len(uses) == 0 {
		return true, nil
	}

	return stream.useTools(ctx, message, display, uses, response.Invalid)
}

func (p *Panel) findTool(name string) (tool, bool) {
	for _, each := range p.toolRegistry() {
		if each.name == name {
			return each, true
		}
	}

	return tool{}, false
}

func (stream *aiStream) execute(ctx context.Context, use toolUse, title string, each *tool, problem string) (map[string]any, map[string]any, error) {
	var blocks []map[string]any
	failed := true
	if problem != "" {
		blocks = failureBlocks(&toolFailure{message: problem, errors: map[string]any{}})
	} else {
		var err error
		called := context.WithValue(ctx, toolCallKey{}, toolCall{source: "ai", name: each.name, conversation: stream.conversation})
		arguments := use.Input
		if arguments == nil {
			arguments = map[string]any{}
		}
		blocks, failed, err = executeTool(called, *each, arguments)
		if err != nil {
			return nil, nil, err
		}
	}
	card := map[string]any{"type": "tool", "id": use.ID, "name": use.Name, "title": title, "blocks": blocks, "failed": failed}
	result := map[string]any{"type": "tool_result", "tool_use_id": use.ID, "content": encoded(blocks), "is_error": failed}

	return card, result, stream.emit("tool", card)
}

func (stream *aiStream) useTools(ctx context.Context, message int64, display []any, uses []toolUse, invalid []string) (bool, error) {
	p := stream.panel
	results := []map[string]any{}
	waiting := []aiWaiting{}
	for _, use := range uses {
		each, known := p.findTool(use.Name)
		problem := ""
		title := use.Name
		switch {
		case slices.Contains(invalid, use.ID):
			problem = aiInvalidInput
		case !known:
			problem = fmt.Sprintf("Unknown tool %q.", use.Name)
		default:
			title = each.title
		}
		if problem == "" && !each.readOnly {
			arguments := use.Input
			if arguments == nil {
				arguments = map[string]any{}
			}
			waiting = append(waiting, aiWaiting{ID: use.ID, Name: use.Name, Title: title, Arguments: arguments})
			continue
		}
		card, result, err := stream.execute(ctx, use, title, &each, problem)
		if err != nil {
			return true, err
		}
		display = append(display, card)
		results = append(results, result)
	}
	if len(waiting) > 0 {
		confirmation := map[string]any{"type": "confirmation", "tools": waiting, "state": "pending"}
		display = append(display, confirmation)
		if err := updateDisplay(ctx, message, display); err != nil {
			return true, err
		}
		pending := encoded(aiPending{Message: message, Results: results, Waiting: waiting})
		if _, err := db.Table("panel_conversations").WhereEq("id", stream.conversation).Update(ctx, db.Values{"pending": pending}); err != nil {
			return true, err
		}

		return true, stream.emit("confirmation", confirmation)
	}
	if err := updateDisplay(ctx, message, display); err != nil {
		return true, err
	}
	_, err := appendMessage(ctx, stream.conversation, "user", results, []any{})

	return false, err
}

func updateDisplay(ctx context.Context, message int64, display []any) error {
	_, err := db.Table("panel_messages").WhereEq("id", message).Update(ctx, db.Values{"display": encoded(display)})

	return err
}

func (stream *aiStream) decide(ctx context.Context, pending aiPending, confirmed bool) error {
	rows, err := db.Table("panel_messages").WhereEq("id", pending.Message).Get[aiMessage](ctx)
	if err != nil || len(rows) == 0 {
		return err
	}
	var display []any
	if err := json.Unmarshal([]byte(rows[0].Display), &display); err != nil {
		return err
	}
	state := "cancelled"
	if confirmed {
		state = "confirmed"
	}
	for _, block := range display {
		if card, ok := block.(map[string]any); ok && card["type"] == "confirmation" && card["state"] == "pending" {
			card["state"] = state
		}
	}
	results := pending.Results
	for _, waiting := range pending.Waiting {
		use := toolUse{ID: waiting.ID, Name: waiting.Name, Input: waiting.Arguments}
		if !confirmed {
			results = append(results, map[string]any{"type": "tool_result", "tool_use_id": waiting.ID, "content": aiCancelled, "is_error": true})
			continue
		}
		each, known := stream.panel.findTool(waiting.Name)
		problem := ""
		if !known {
			problem = fmt.Sprintf("Unknown tool %q.", waiting.Name)
		}
		card, result, err := stream.execute(ctx, use, waiting.Title, &each, problem)
		if err != nil {
			return err
		}
		display = append(display, card)
		results = append(results, result)
	}
	if err := updateDisplay(ctx, pending.Message, display); err != nil {
		return err
	}
	_, err = appendMessage(ctx, stream.conversation, "user", results, []any{})

	return err
}

func (p *Panel) aiTools(ctx context.Context) ([]map[string]any, error) {
	listed, err := p.listTools(ctx)
	if err != nil {
		return nil, err
	}
	tools := make([]map[string]any, 0, len(listed))
	for _, each := range listed {
		tools = append(tools, map[string]any{
			"name":         each["name"],
			"description":  each["description"],
			"input_schema": each["inputSchema"],
		})
	}

	return tools, nil
}

func (p *Panel) contextBlock(r *web.Request, page aiContext) (string, error) {
	ctx := r.Context()
	lines := []string{"<context>"}
	described, err := p.presentUser(r)
	if err != nil {
		return "", err
	}
	if person, ok := described.(map[string]any); ok {
		lines = append(lines, fmt.Sprintf("Admin: %v <%v>", person["name"], person["email"]))
	}
	if teams, ok := sharedTeams(ctx).(map[string]any); ok {
		if current, ok := teams["current"].(map[string]any); ok {
			lines = append(lines, fmt.Sprintf("Team: %v", current["label"]))
		}
	}
	definition, found := p.registry[page.Resource]
	if found {
		lines = append(lines, "Page: "+definition.ResourceLabel())
		if page.Record != nil {
			title, visible, err := definition.recordTitle(ctx, *page.Record)
			if err != nil {
				return "", err
			}
			if visible {
				lines = append(lines, fmt.Sprintf("Record: %s #%d, %s", strings.ToLower(definition.singularLabel()), *page.Record, title))
			}
		}
	}
	if page.Search != "" {
		lines = append(lines, "Search: "+page.Search)
	}
	if len(page.Filters) > 0 {
		pairs := []string{}
		for _, name := range slices.Sorted(maps.Keys(page.Filters)) {
			pairs = append(pairs, name+"="+page.Filters[name])
		}
		lines = append(lines, "Filters: "+strings.Join(pairs, ", "))
	}
	if found {
		featured, err := p.featuredTools(ctx, page.Resource)
		if err != nil {
			return "", err
		}
		if len(featured) > 0 {
			lines = append(lines, "Featured tools: "+strings.Join(featured, ", "))
		}
	}
	lines = append(lines, "</context>")

	return strings.Join(lines, "\n"), nil
}

func (p *Panel) featuredTools(ctx context.Context, resource string) ([]string, error) {
	names := []string{}
	for _, each := range p.toolRegistry() {
		if !slices.Contains(each.features, resource) {
			continue
		}
		allowed, err := each.listed(ctx)
		if err != nil {
			return nil, err
		}
		if allowed {
			names = append(names, each.name)
		}
	}

	return names, nil
}
