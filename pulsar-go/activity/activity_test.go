package activity_test

import (
	"context"
	"testing"

	"panel.local/panel"
	"panel.local/panel/activity"
)

type gadget struct {
	ID   int64
	Name string `db:"name"`
}

type person struct {
	ID   int64
	Name string `db:"name"`
}

var gadgets = panel.Resource[gadget, person]{Key: "gadgets", Label: "Gadgets", Name: "Gadget", Fields: []panel.Field{panel.Text("Name", "name")}}

var people = panel.Resource[person, person]{Key: "people", Label: "People", Name: "Person", Fields: []panel.Field{panel.Text("Name", "name")}}

func TestInstallAddsTheActivityResourceAndTheActionHook(t *testing.T) {
	options := panel.Options{Resources: []panel.ResourceDefinition{gadgets, people}}

	if err := activity.Install[person](&options, activity.Config[person]{Users: "people"}); err != nil {
		t.Fatal(err)
	}

	if len(options.Resources) != 3 || options.Resources[2].ResourceKey() != "activity" {
		t.Fatalf("resources = %d, want gadgets, people and activity", len(options.Resources))
	}
	if options.ActionRan == nil {
		t.Fatal("ActionRan isn't set")
	}
	if err := options.Resources[2].Validate(); err != nil {
		t.Fatalf("activity resource is invalid: %v", err)
	}
}

func TestInstallKeepsAnEarlierActionHook(t *testing.T) {
	options := panel.Options{Resources: []panel.ResourceDefinition{gadgets}}
	called := false
	options.ActionRan = func(_ context.Context, _, _ string, _ any) error {
		called = true

		return nil
	}

	if err := activity.Install[person](&options, activity.Config[person]{}); err != nil {
		t.Fatal(err)
	}
	if err := options.ActionRan(context.Background(), "unknown", "close", int64(1)); err != nil {
		t.Fatal(err)
	}

	if !called {
		t.Fatal("the earlier ActionRan wasn't called")
	}
}

func TestInstallRefusesATakenKey(t *testing.T) {
	taken := panel.Resource[gadget, person]{Key: "activity", Label: "Activity", Name: "Activity"}
	options := panel.Options{Resources: []panel.ResourceDefinition{taken}}

	err := activity.Install[person](&options, activity.Config[person]{})

	if err == nil || err.Error() != `panel: a resource already uses the key "activity"` {
		t.Fatalf("Install = %v, want the taken-key error", err)
	}
}

func TestInstallRefusesAnUnknownUsersResource(t *testing.T) {
	options := panel.Options{Resources: []panel.ResourceDefinition{gadgets}}

	err := activity.Install[person](&options, activity.Config[person]{Users: "staff"})

	if err == nil || err.Error() != `panel: activity Users names "staff", which isn't a resource` {
		t.Fatalf("Install = %v, want the unknown-users error", err)
	}
}
