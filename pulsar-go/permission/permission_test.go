package permission_test

import (
	"context"
	"slices"
	"strings"
	"testing"

	"panel.local/panel"
	"panel.local/panel/permission"
)

type operator struct{ ID int64 }

type ticket struct {
	ID      int64  `json:"id"`
	Subject string `json:"subject"`
}

func closeTicket(context.Context, *operator, ticket, panel.Input) error {
	return nil
}

var tickets = panel.Resource[ticket, operator]{
	Key:    "tickets",
	Label:  "Tickets",
	Name:   "Ticket",
	Fields: []panel.Field{panel.Text("Subject", "subject")},
	Actions: []panel.Action[ticket, operator]{
		{Key: "close", Label: "Close", Run: closeTicket},
	},
}

func TestNamesCoverEveryAbilityAndAction(t *testing.T) {
	want := []string{"view tickets", "create tickets", "update tickets", "delete tickets", "run close on tickets"}

	if names := permission.Names(tickets); !slices.Equal(names, want) {
		t.Fatalf("Names() = %v, want %v", names, want)
	}
}

func TestInstallAddsRolesAndPermissionsAndTheActionGate(t *testing.T) {
	options := panel.Options{Resources: []panel.ResourceDefinition{tickets}}

	if err := permission.Install[operator](&options, permission.Config{}); err != nil {
		t.Fatal(err)
	}

	keys := []string{}
	for _, definition := range options.Resources {
		keys = append(keys, definition.ResourceKey())
	}
	if !slices.Equal(keys, []string{"tickets", "roles", "permissions"}) {
		t.Fatalf("resources = %v", keys)
	}
	if options.ActionGate == nil {
		t.Fatal("Install() set no action gate")
	}
	for _, definition := range options.Resources {
		if err := definition.Validate(); err != nil {
			t.Fatalf("%s: %v", definition.ResourceKey(), err)
		}
	}
}

func installError(config permission.Config) error {
	options := panel.Options{Resources: []panel.ResourceDefinition{tickets}}

	return permission.Install[operator](&options, config)
}

func TestInstallRejectsAnUnknownMode(t *testing.T) {
	err := installError(permission.Config{Mode: "chaos"})

	if err == nil || err.Error() != `panel: permission mode "chaos" must be hybrid, code or ui` {
		t.Fatalf("Install() = %v", err)
	}
}

func TestInstallRejectsCodeRolesNamingUnknownPermissions(t *testing.T) {
	err := installError(permission.Config{Roles: []permission.Role{{Name: "clerk", Permissions: []string{"view tickets", "fly tickets"}}}})

	if err == nil || err.Error() != `panel: role "clerk" grants "fly tickets", which is neither generated nor declared in Permissions` {
		t.Fatalf("Install() = %v", err)
	}
}

func TestInstallAcceptsDeclaredPermissionsAndTheWildcard(t *testing.T) {
	err := installError(permission.Config{
		Permissions: []string{"export tickets"},
		Roles: []permission.Role{
			{Name: "clerk", Permissions: []string{"view tickets", "export tickets"}},
			{Name: "boss", Permissions: []string{"*"}},
		},
	})

	if err != nil {
		t.Fatalf("Install() = %v", err)
	}
}

func TestInstallRejectsDuplicateCodeRoles(t *testing.T) {
	err := installError(permission.Config{Roles: []permission.Role{{Name: "clerk"}, {Name: "clerk"}}})

	if err == nil || !strings.Contains(err.Error(), `two code roles use the name "clerk"`) {
		t.Fatalf("Install() = %v", err)
	}
}
