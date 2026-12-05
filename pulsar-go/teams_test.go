package panel_test

import (
	"context"
	"testing"

	"panel.local/panel"
)

func TestWithTeamSetsTheTeamForCallsOutsideARequest(t *testing.T) {
	ctx := panel.WithTeam(context.Background(), "7")

	if team := panel.TeamID(ctx); team != "7" {
		t.Fatalf("TeamID() = %q, want 7", team)
	}
	if team := panel.TeamID(context.Background()); team != "" {
		t.Fatalf("TeamID() without a team = %q, want empty", team)
	}
}
