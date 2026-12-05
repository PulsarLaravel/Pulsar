package permission

import (
	"context"
	"errors"
	"fmt"
	"slices"
	"strings"
	"sync"

	spatie "github.com/spatie/laravel-permission-go"
	"go.laravel.com/auth"
	"go.laravel.com/validation"
	"go.laravel.com/web"

	"panel.local/panel"
)

type Mode string

const (
	Hybrid Mode = "hybrid"
	Code   Mode = "code"
	UI     Mode = "ui"
)

const everything = "*"

const escalationMessage = "You can't grant permissions you don't have."

type Role struct {
	Name        string
	Permissions []string
}

type Config struct {
	Mode        Mode
	Roles       []Role
	Permissions []string
	SuperAdmin  string
	SystemTeam  string
	Guard       string
	Tools       []panel.ToolDefinition
}

func (config Config) withDefaults() Config {
	if config.Mode == "" {
		config.Mode = Hybrid
	}
	if config.SuperAdmin == "" {
		config.SuperAdmin = "super-admin"
	}
	if config.SystemTeam == "" {
		config.SystemTeam = "0"
	}
	if config.Guard == "" {
		config.Guard = "web"
	}

	return config
}

func (config Config) codeRole(name string) bool {
	if config.Mode == UI {
		return false
	}

	return slices.ContainsFunc(config.Roles, func(role Role) bool { return role.Name == name })
}

func Names(definitions ...panel.ResourceDefinition) []string {
	names := []string{}
	for _, definition := range definitions {
		key := definition.ResourceKey()
		for _, ability := range []string{"view", "create", "update", "delete"} {
			names = append(names, ability+" "+key)
		}
		for _, action := range definition.ActionList() {
			names = append(names, fmt.Sprintf("run %s on %s", action.Key, key))
		}
	}

	return names
}

type catalog struct {
	config    Config
	generated []string
	groups    map[string]string
	labels    map[string]string
}

func newCatalog(config Config, definitions []panel.ResourceDefinition, tools []panel.ToolDefinition) catalog {
	all := append(slices.Clone(definitions), rolesDefinition, permissionsDefinition)
	built := catalog{config: config, groups: map[string]string{}, labels: map[string]string{}}
	for _, definition := range all {
		key := definition.ResourceKey()
		for _, ability := range []string{"view", "create", "update", "delete"} {
			name := ability + " " + key
			built.generated = append(built.generated, name)
			built.groups[name] = definition.ResourceLabel()
			built.labels[name] = strings.ToUpper(ability[:1]) + ability[1:]
		}
		for _, action := range definition.ActionList() {
			name := fmt.Sprintf("run %s on %s", action.Key, key)
			built.generated = append(built.generated, name)
			built.groups[name] = definition.ResourceLabel()
			built.labels[name] = action.Label
		}
	}
	for _, definition := range tools {
		name := "use " + definition.ToolName()
		built.generated = append(built.generated, name)
		built.groups[name] = "Tools"
		built.labels[name] = definition.ToolName()
	}

	return built
}

func (built catalog) codePermission(name string) bool {
	return slices.Contains(built.generated, name) || slices.Contains(built.config.Permissions, name)
}

func (built catalog) declared() []string {
	return append(slices.Clone(built.generated), built.config.Permissions...)
}

func (built catalog) validate() error {
	switch built.config.Mode {
	case Hybrid, Code, UI:
	default:
		return fmt.Errorf("panel: permission mode %q must be hybrid, code or ui", built.config.Mode)
	}
	seen := map[string]bool{}
	for _, role := range built.config.Roles {
		if strings.TrimSpace(role.Name) == "" {
			return fmt.Errorf("panel: a code role has no name")
		}
		if seen[role.Name] {
			return fmt.Errorf("panel: two code roles use the name %q", role.Name)
		}
		seen[role.Name] = true
		for _, name := range role.Permissions {
			if name != everything && !built.codePermission(name) {
				return fmt.Errorf("panel: role %q grants %q, which is neither generated nor declared in Permissions", role.Name, name)
			}
		}
	}

	return nil
}

func (built catalog) grants(role Role) []string {
	if slices.Contains(role.Permissions, everything) {
		return built.declared()
	}

	return role.Permissions
}

func Install[U any](options *panel.Options, config Config) error {
	config = config.withDefaults()
	built := newCatalog(config, options.Resources, options.Tools)
	if err := built.validate(); err != nil {
		return err
	}

	options.Resources = append(options.Resources, roles[U](built), permissions[U](built))
	options.ActionGate = func(ctx context.Context, resource, action string) (bool, error) {
		return Can(ctx, auth.User[U](ctx), fmt.Sprintf("run %s on %s", action, resource))
	}
	options.ToolGate = func(ctx context.Context, name string) (bool, error) {
		return Can(ctx, auth.User[U](ctx), "use "+name)
	}

	gate := options.Gate
	var mu sync.Mutex
	synced := false
	options.Gate = func(r *web.Request) (bool, error) {
		mu.Lock()
		if !synced {
			if err := built.sync(r.Context()); err != nil {
				mu.Unlock()

				return false, err
			}
			synced = true
		}
		mu.Unlock()
		if gate == nil {
			return false, nil
		}

		return gate(r)
	}

	return nil
}

func Sync(ctx context.Context, config Config, definitions ...panel.ResourceDefinition) error {
	config = config.withDefaults()
	built := newCatalog(config, definitions, config.Tools)
	if err := built.validate(); err != nil {
		return err
	}

	return built.sync(ctx)
}

func (built catalog) sync(ctx context.Context) error {
	ctx = spatie.WithTeam(ctx, built.config.SystemTeam)
	registrar := spatie.From(ctx)
	for _, name := range built.declared() {
		if _, err := registrar.FindOrCreatePermission(ctx, name, built.config.Guard); err != nil {
			return err
		}
	}
	if built.config.Mode == UI {
		return nil
	}
	for _, role := range built.config.Roles {
		found, err := registrar.FindRole(ctx, spatie.Name(role.Name), built.config.Guard)
		if err != nil && !isNotFound(err) {
			return err
		}
		if isNotFound(err) {
			found, err = registrar.CreateGlobalRole(ctx, role.Name, built.config.Guard)
			if err != nil {
				return err
			}
		}
		refs := []spatie.Ref{}
		for _, name := range built.grants(role) {
			refs = append(refs, spatie.Name(name))
		}
		if err := registrar.SyncRolePermissions(ctx, spatie.FromModel(found), built.config.Guard, refs...); err != nil {
			return err
		}
	}

	return nil
}

func Can[U any](ctx context.Context, user *U, name string) (bool, error) {
	if user == nil {
		return false, nil
	}
	allowed, err := spatie.Can(ctx, user, spatie.Name(name))
	if isNotFound(err) {
		return false, nil
	}

	return allowed, err
}

func Allow[U any](ctx context.Context, user *U, name string) error {
	allowed, err := Can(ctx, user, name)
	if err != nil {
		return err
	}

	return auth.Allow(allowed)
}

func Policy[M, U any](key string) panel.Policy[M, U] {
	ability := func(name string) auth.Ability[U] {
		return func(ctx context.Context, user *U) error {
			return Allow(ctx, user, name+" "+key)
		}
	}

	return panel.Policy[M, U]{
		ViewAny: ability("view"),
		Create:  ability("create"),
		View:    func(*M) auth.Ability[U] { return ability("view") },
		Update:  func(*M) auth.Ability[U] { return ability("update") },
		Delete:  func(*M) auth.Ability[U] { return ability("delete") },
	}
}

func Spatie(config Config) func(*spatie.Config) {
	config = config.withDefaults()

	return func(settings *spatie.Config) {
		settings.TeamResolver = func(ctx context.Context) string {
			if team := spatie.TeamID(ctx); team != "" {
				return team
			}

			return panel.TeamID(ctx)
		}
		settings.Before = func(ctx context.Context, subject spatie.Subject, _ spatie.Ref) (bool, bool, error) {
			user, err := spatie.From(ctx).User(subject)
			if err != nil {
				return false, false, err
			}
			held, err := user.HasRole(spatie.WithTeam(ctx, config.SystemTeam), spatie.Name(config.SuperAdmin))
			if err != nil || !held {
				return false, false, err
			}

			return true, true, nil
		}
	}
}

func isSuperAdmin[U any](ctx context.Context, config Config, user *U) (bool, error) {
	if user == nil {
		return false, nil
	}
	held, err := spatie.HasRole(spatie.WithTeam(ctx, config.SystemTeam), user, spatie.Name(config.SuperAdmin))
	if isNotFound(err) {
		return false, nil
	}

	return held, err
}

func heldPermissions[U any](ctx context.Context, user *U) (map[string]bool, error) {
	held := map[string]bool{}
	if user == nil {
		return held, nil
	}
	subject, err := spatie.For(ctx, user)
	if err != nil {
		return nil, err
	}
	granted, err := subject.AllPermissions(ctx)
	if err != nil {
		return nil, err
	}
	for _, permission := range granted {
		held[permission.Name] = true
	}

	return held, nil
}

func checkGrant[U any](ctx context.Context, config Config, field string, wanted []string) error {
	editor := auth.User[U](ctx)
	unrestricted, err := isSuperAdmin(ctx, config, editor)
	if err != nil || unrestricted {
		return err
	}
	held, err := heldPermissions(ctx, editor)
	if err != nil {
		return err
	}
	for _, name := range wanted {
		if !held[name] {
			var invalid validation.Errors
			invalid.Add(field, escalationMessage)

			return &web.InputError{Fields: invalid}
		}
	}

	return nil
}

func checkSuperAdminChange[U any](ctx context.Context, config Config, field string, before, after bool) error {
	if before == after {
		return nil
	}
	unrestricted, err := isSuperAdmin(ctx, config, auth.User[U](ctx))
	if err != nil || unrestricted {
		return err
	}
	var invalid validation.Errors
	invalid.Add(field, escalationMessage)

	return &web.InputError{Fields: invalid}
}

func added(chosen []any, existing []string) []string {
	fresh := []string{}
	for _, value := range chosen {
		name := fmt.Sprint(value)
		if !slices.Contains(existing, name) {
			fresh = append(fresh, name)
		}
	}

	return fresh
}

func isNotFound(err error) bool {
	return errors.Is(err, spatie.ErrNotFound)
}
