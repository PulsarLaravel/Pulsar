package panel

import (
	"context"
	"fmt"

	"go.laravel.com/validation"
	"go.laravel.com/web"
)

const teamSessionKey = "panel.team"

type Team struct {
	ID    string
	Label string
}

type teamKey struct{}

type actionGateKey struct{}

type actionRanKey struct{}

type inPanelKey struct{}

type markdownKey struct{}

func InPanel(ctx context.Context) bool {
	inside, _ := ctx.Value(inPanelKey{}).(bool)

	return inside
}

func WithTeam(ctx context.Context, team string) context.Context {
	return context.WithValue(ctx, teamKey{}, team)
}

func TeamID(ctx context.Context) string {
	id, _ := ctx.Value(teamKey{}).(string)

	return id
}

func withActionGate(ctx context.Context, gate func(ctx context.Context, resource, action string) (bool, error)) context.Context {
	if gate == nil {
		return ctx
	}

	return context.WithValue(ctx, actionGateKey{}, gate)
}

func actionGated(ctx context.Context, resource, action string) (bool, error) {
	gate, ok := ctx.Value(actionGateKey{}).(func(ctx context.Context, resource, action string) (bool, error))
	if !ok {
		return true, nil
	}

	return gate(ctx, resource, action)
}

func actionRanHook(ctx context.Context) func(ctx context.Context, resource, action string, id any) error {
	ran, _ := ctx.Value(actionRanKey{}).(func(ctx context.Context, resource, action string, id any) error)

	return ran
}

func markdownRenderer(ctx context.Context) func(ctx context.Context, source string) (string, error) {
	render, _ := ctx.Value(markdownKey{}).(func(ctx context.Context, source string) (string, error))

	return render
}

type teamsKey struct{}

func (p *Panel) withPanelContext(r *web.Request) (*web.Request, error) {
	ctx := p.baseContext(r.Context())
	if p.options.Teams == nil || !signedIn(r) {
		return r.WithContext(ctx), nil
	}

	teams, err := p.options.Teams(r.WithContext(ctx))
	if err != nil {
		return nil, err
	}
	current := currentTeam(teams, fmt.Sprint(r.Session().Get(teamSessionKey)))
	if current != nil {
		ctx = context.WithValue(ctx, teamKey{}, current.ID)
	}
	ctx = context.WithValue(ctx, teamsKey{}, describeTeams(current, teams))

	return r.WithContext(ctx), nil
}

func (p *Panel) baseContext(parent context.Context) context.Context {
	ctx := withActionGate(parent, p.options.ActionGate)
	ctx = context.WithValue(ctx, inPanelKey{}, true)
	ctx = context.WithValue(ctx, panelPathKey{}, p.options.Path)
	ctx = context.WithValue(ctx, uploadDiskKey{}, p.options.UploadDisk)
	if p.options.ActionRan != nil {
		ctx = context.WithValue(ctx, actionRanKey{}, p.options.ActionRan)
	}
	if p.options.Spreadsheets != nil {
		ctx = context.WithValue(ctx, spreadsheetsKey{}, p.options.Spreadsheets)
	}
	if p.options.RenderMarkdown != nil {
		ctx = context.WithValue(ctx, markdownKey{}, p.options.RenderMarkdown)
	}
	if p.options.ToolGate != nil {
		ctx = context.WithValue(ctx, toolGateKey{}, p.options.ToolGate)
	}

	return ctx
}

func sharedTeams(ctx context.Context) any {
	described, ok := ctx.Value(teamsKey{}).(map[string]any)
	if !ok {
		return nil
	}

	return described
}

func currentTeam(teams []Team, chosen string) *Team {
	for index := range teams {
		if teams[index].ID == chosen {
			return &teams[index]
		}
	}
	if len(teams) == 0 {
		return nil
	}

	return &teams[0]
}

func describeTeams(current *Team, teams []Team) map[string]any {
	options := make([]map[string]any, 0, len(teams))
	for _, team := range teams {
		options = append(options, map[string]any{"id": team.ID, "label": team.Label})
	}
	described := map[string]any{"current": nil, "options": options}
	if current != nil {
		described["current"] = map[string]any{"id": current.ID, "label": current.Label}
	}

	return described
}

func (p *Panel) switchTeam(r *web.Request) *web.Response {
	if p.options.Teams == nil {
		return web.Abort(404)
	}
	body, err := r.JSON[map[string]any]()
	if err != nil {
		return web.Fail(err)
	}
	teams, err := p.options.Teams(r)
	if err != nil {
		return web.Fail(err)
	}
	chosen := fmt.Sprint(body["team"])
	for _, team := range teams {
		if team.ID == chosen {
			r.Session().Put(teamSessionKey, team.ID)

			return web.Redirect(p.options.Path)
		}
	}

	var invalid validation.Errors
	invalid.Add("team", "Choose one of your teams.")

	return web.Fail(&web.InputError{Fields: invalid})
}
