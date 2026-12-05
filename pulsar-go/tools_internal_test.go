package panel

import (
	"context"
	"strings"
	"testing"
)

type sampleInput struct {
	Name string `json:"name"`
}

type sampleUser struct{}

func sampleTool(name string) Tool[sampleInput, sampleUser] {
	return Tool[sampleInput, sampleUser]{
		Name: name,
		Handle: func(context.Context, *sampleUser, sampleInput) ([]Block, error) {
			return nil, nil
		},
	}
}

func TestToolNamesMustBeValidAndUnique(t *testing.T) {
	cases := map[string][]ToolDefinition{
		`panel: tool name "Find Cars" must match ^[a-z][a-z0-9_]{0,63}$`: {sampleTool("Find Cars")},
		`panel: two tools use the name "find_cars"`:                      {sampleTool("find_cars"), sampleTool("find_cars")},
		`panel: tool "find_cars" has no Handle`:                          {Tool[sampleInput, sampleUser]{Name: "find_cars"}},
	}
	for want, tools := range cases {
		err := validateTools(nil, tools)
		if err == nil || !strings.Contains(err.Error(), want) {
			t.Fatalf("err = %v, want %q", err, want)
		}
	}
	if err := validateTools(nil, []ToolDefinition{sampleTool("find_cars")}); err != nil {
		t.Fatal(err)
	}
}
