package panel

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"net/http"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	"go.laravel.com/auth"
	"go.laravel.com/db"
	"go.laravel.com/inertia"
	"go.laravel.com/schema"
	"go.laravel.com/validation"
	"go.laravel.com/web"
)

const tokenNameMax = 60

type MCPConfig struct {
	authenticate func() web.Middleware
}

func MCP[U any]() *MCPConfig {
	return &MCPConfig{authenticate: func() web.Middleware {
		return auth.Via[U](func(r *web.Request) (*U, error) {
			token, ok := r.Context().Value(tokenKey{}).(apiToken)
			if !ok {
				return nil, nil
			}

			return auth.ModelUsers[U]{}.Find(r.Context(), token.UserID)
		})
	}}
}

type apiToken struct {
	ID         int64      `db:"id"`
	UserID     string     `db:"user_id"`
	TeamID     *string    `db:"team_id"`
	Name       string     `db:"name"`
	TokenHash  string     `db:"token_hash"`
	LastUsedAt *time.Time `db:"last_used_at"`
	CreatedAt  time.Time  `db:"created_at"`
}

type tokenKey struct{}

var tokenMigration = db.Migration{Name: "2026_12_05_000001_create_panel_tokens", Run: func(ctx context.Context) error {
	return schema.Create(ctx, "panel_tokens", func(t *schema.Blueprint) {
		t.ID()
		t.String("user_id").Index()
		t.String("team_id").Nullable()
		t.String("name")
		t.String("token_hash").Unique()
		t.Timestamp("last_used_at").Nullable()
		t.Timestamp("created_at")
	})
}}

func hashToken(plain string) string {
	digest := sha256.Sum256([]byte(plain))

	return hex.EncodeToString(digest[:])
}

func IssueToken(ctx context.Context, userID, teamID, name string) (string, error) {
	secret := make([]byte, 20)
	if _, err := rand.Read(secret); err != nil {
		return "", err
	}
	plain := "panel_" + hex.EncodeToString(secret)
	var team any
	if teamID != "" {
		team = teamID
	}
	err := db.Table("panel_tokens").Insert(ctx, db.Values{
		"user_id":    userID,
		"team_id":    team,
		"name":       name,
		"token_hash": hashToken(plain),
		"created_at": time.Now().UTC(),
	})
	if err != nil {
		return "", err
	}

	return plain, nil
}

func tokenProblem(name string) string {
	if name == "" {
		return "The name field is required."
	}
	if utf8.RuneCountInString(name) > tokenNameMax {
		return "The name field must not be greater than 60 characters."
	}

	return ""
}

func (p *Panel) tokensURL() any {
	if p.options.MCP == nil {
		return nil
	}

	return p.options.Path + "/tokens"
}

func (p *Panel) tokensPage(r *web.Request) *web.Response {
	ctx := r.Context()
	tokens, err := db.Table("panel_tokens").WhereEq("user_id", auth.ID(ctx)).OrderByDesc("id").Get[apiToken](ctx)
	if err != nil {
		return web.Fail(err)
	}
	labels, err := p.teamLabels(r)
	if err != nil {
		return web.Fail(err)
	}
	listed := make([]map[string]any, 0, len(tokens))
	for _, token := range tokens {
		listed = append(listed, map[string]any{
			"id":           token.ID,
			"name":         token.Name,
			"team":         teamLabel(labels, token.TeamID),
			"last_used_at": encodeValue(token.LastUsedAt),
			"created_at":   encodeValue(token.CreatedAt),
		})
	}

	return p.Render(r, "Panel/Tokens", map[string]any{"tokens": listed, "mcp_url": absoluteURL(r, p.options.Path+"/mcp")})
}

func (p *Panel) teamLabels(r *web.Request) (map[string]string, error) {
	labels := map[string]string{}
	if p.options.Teams == nil {
		return labels, nil
	}
	teams, err := p.options.Teams(r)
	if err != nil {
		return nil, err
	}
	for _, team := range teams {
		labels[team.ID] = team.Label
	}

	return labels, nil
}

func teamLabel(labels map[string]string, team *string) any {
	if team == nil {
		return nil
	}
	if label, ok := labels[*team]; ok {
		return label
	}

	return *team
}

func absoluteURL(r *web.Request, path string) string {
	scheme := "http"
	if r.TLS != nil {
		scheme = "https"
	}

	return scheme + "://" + r.Host + path
}

func (p *Panel) createToken(r *web.Request) *web.Response {
	input, err := r.JSON[map[string]any]()
	if err != nil {
		return web.Fail(err)
	}
	name, _ := input["name"].(string)
	name = strings.TrimSpace(name)
	if problem := tokenProblem(name); problem != "" {
		return web.Fail(&web.InputError{Fields: validation.Errors{{Field: "name", Messages: []string{problem}}}})
	}
	ctx := r.Context()
	plain, err := IssueToken(ctx, auth.ID(ctx), TeamID(ctx), name)
	if err != nil {
		return web.Fail(err)
	}
	inertia.Flash(r, "token", plain)

	return web.Redirect(p.options.Path + "/tokens")
}

func (p *Panel) revokeToken(r *web.Request) *web.Response {
	id, err := strconv.ParseInt(r.PathValue("id"), 10, 64)
	if err != nil {
		return web.Abort(http.StatusNotFound)
	}
	ctx := r.Context()
	removed, err := db.Table("panel_tokens").WhereEq("id", id).WhereEq("user_id", auth.ID(ctx)).Delete(ctx)
	if err != nil {
		return web.Fail(err)
	}
	if removed == 0 {
		return web.Abort(http.StatusNotFound)
	}
	inertia.Flash(r, "toast", "Revoked.")

	return web.Redirect(p.options.Path + "/tokens")
}

type bearerToken struct{}

func unauthenticated() *web.Response {
	return web.JSON(map[string]any{"message": "Unauthenticated."}).WithStatus(http.StatusUnauthorized).WithHeader("WWW-Authenticate", "Bearer")
}

func (bearerToken) Handle(r *web.Request, next web.Next) *web.Response {
	plain, found := strings.CutPrefix(r.Header.Get("Authorization"), "Bearer ")
	plain = strings.TrimSpace(plain)
	if !found || plain == "" {
		return unauthenticated()
	}
	ctx := r.Context()
	tokens, err := db.Table("panel_tokens").WhereEq("token_hash", hashToken(plain)).Get[apiToken](ctx)
	if err != nil {
		return web.Fail(err)
	}
	if len(tokens) == 0 {
		return unauthenticated()
	}
	if _, err := db.Table("panel_tokens").WhereEq("id", tokens[0].ID).Update(ctx, db.Values{"last_used_at": time.Now().UTC()}); err != nil {
		return web.Fail(err)
	}

	return next(r.WithContext(context.WithValue(ctx, tokenKey{}, tokens[0])))
}

type mcpContext struct {
	panel *Panel
}

var errTokenTeam = errors.New("panel: the token's team is no longer the user's")

func (middleware mcpContext) Handle(r *web.Request, next web.Next) *web.Response {
	r, err := middleware.panel.withTokenContext(r)
	if errors.Is(err, errTokenTeam) {
		return web.Abort(http.StatusForbidden)
	}
	if err != nil {
		return web.Fail(err)
	}

	return next(r)
}

func (p *Panel) withTokenContext(r *web.Request) (*web.Request, error) {
	ctx := p.baseContext(r.Context())
	token, _ := ctx.Value(tokenKey{}).(apiToken)
	if p.options.Teams == nil {
		return r.WithContext(ctx), nil
	}
	teams, err := p.options.Teams(r.WithContext(ctx))
	if err != nil {
		return nil, err
	}
	chosen := ""
	if token.TeamID != nil {
		chosen = *token.TeamID
	}
	for index := range teams {
		if teams[index].ID != chosen {
			continue
		}
		ctx = context.WithValue(ctx, teamKey{}, chosen)
		ctx = context.WithValue(ctx, teamsKey{}, describeTeams(&teams[index], teams))

		return r.WithContext(ctx), nil
	}

	return nil, errTokenTeam
}
