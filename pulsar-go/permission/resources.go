package permission

import (
	"context"
	"fmt"
	"slices"

	spatie "github.com/spatie/laravel-permission-go"
	"go.laravel.com/auth"
	"go.laravel.com/model"

	"panel.local/panel"
)

type roleRecord struct {
	ID        int64  `json:"id"`
	Name      string `json:"name"`
	GuardName string `json:"guard_name"`
	TeamID    string `json:"team_id"`
}

func (roleRecord) TableName() string { return "roles" }

type permissionRecord struct {
	ID        int64  `json:"id"`
	Name      string `json:"name"`
	GuardName string `json:"guard_name"`
}

func (permissionRecord) TableName() string { return "permissions" }

type nobody struct{}

var rolesDefinition panel.ResourceDefinition = panel.Resource[roleRecord, nobody]{Key: "roles", Label: "Roles", Name: "Role"}

var permissionsDefinition panel.ResourceDefinition = panel.Resource[permissionRecord, nobody]{Key: "permissions", Label: "Permissions", Name: "Permission"}

var managedBadge = map[string]string{"code": "neutral", "panel": "info"}

func managed(code bool) any {
	if code {
		return "code"
	}

	return "panel"
}

func ability[U any](name string) auth.Ability[U] {
	return func(ctx context.Context, user *U) error {
		return Allow(ctx, user, name)
	}
}

func lockedAbility[M, U any](built catalog, name string, locked func(*M) bool) func(*M) auth.Ability[U] {
	return func(record *M) auth.Ability[U] {
		return func(ctx context.Context, user *U) error {
			if built.config.Mode == Code || locked(record) {
				return auth.Deny("This is managed in code.")
			}

			return Allow(ctx, user, name)
		}
	}
}

func ownedRole[U any](built catalog, next func(*roleRecord) auth.Ability[U]) func(*roleRecord) auth.Ability[U] {
	return func(role *roleRecord) auth.Ability[U] {
		return func(ctx context.Context, user *U) error {
			if role.TeamID != built.owningTeam(ctx) {
				return auth.Deny("This role is shared by every team. Switch to the system team to change it.")
			}

			return next(role)(ctx, user)
		}
	}
}

const sharedPermissions = "Permissions are shared by every team. Switch to the system team to change them."

func systemOnly[U any](built catalog, next auth.Ability[U]) auth.Ability[U] {
	return func(ctx context.Context, user *U) error {
		if built.owningTeam(ctx) != "" {
			return auth.Deny(sharedPermissions)
		}

		return next(ctx, user)
	}
}

func systemRecord[M, U any](built catalog, next func(*M) auth.Ability[U]) func(*M) auth.Ability[U] {
	return func(record *M) auth.Ability[U] {
		return systemOnly(built, next(record))
	}
}

func unlessCode[U any](built catalog, name string) auth.Ability[U] {
	return func(ctx context.Context, user *U) error {
		if built.config.Mode == Code {
			return auth.Deny("This is managed in code.")
		}

		return Allow(ctx, user, name)
	}
}

func roles[U any](built catalog) panel.Resource[roleRecord, U] {
	locked := func(role *roleRecord) bool { return built.config.codeRole(role.Name) }

	return panel.Resource[roleRecord, U]{
		Key:   "roles",
		Label: "Roles",
		Name:  "Role",
		Group: "Admin",
		Icon:  "shield",
		Fields: []panel.Field{
			panel.Text("Name", "name").Required().Max(191).Unique().Searchable(),
			panel.Computed(panel.Badge("Managed in", "managed").Map(managedBadge), func(role roleRecord) any {
				return managed(built.config.codeRole(role.Name))
			}),
			panel.Checklist[roleRecord]("Permissions", "permissions", built.permissionOptions, built.rolePermissions, func(ctx context.Context, role roleRecord, values []any) error {
				return saveRolePermissions[U](ctx, built, role, values)
			}),
		},
		Policy: panel.Policy[roleRecord, U]{
			ViewAny: ability[U]("view roles"),
			Create:  unlessCode[U](built, "create roles"),
			View:    func(*roleRecord) auth.Ability[U] { return ability[U]("view roles") },
			Update:  ownedRole[U](built, lockedAbility[roleRecord, U](built, "update roles", locked)),
			Delete:  ownedRole[U](built, lockedAbility[roleRecord, U](built, "delete roles", locked)),
		},
		Scope: func(ctx context.Context, _ *U, query *model.Builder[roleRecord]) (*model.Builder[roleRecord], error) {
			return built.visibleRoles(ctx, query), nil
		},
		Defaults: func(ctx context.Context, _ *U) (map[string]any, error) {
			return map[string]any{"guard_name": built.config.Guard, "team_id": built.owningTeam(ctx)}, nil
		},
		Title: func(role roleRecord) string { return role.Name },
	}
}

func permissions[U any](built catalog) panel.Resource[permissionRecord, U] {
	locked := func(record *permissionRecord) bool { return built.codePermission(record.Name) }

	return panel.Resource[permissionRecord, U]{
		Key:   "permissions",
		Label: "Permissions",
		Name:  "Permission",
		Group: "Admin",
		Icon:  "key-round",
		Fields: []panel.Field{
			panel.Text("Name", "name").Required().Max(191).Unique().Searchable(),
			panel.Computed(panel.Badge("Managed in", "managed").Map(managedBadge), func(record permissionRecord) any {
				return managed(built.codePermission(record.Name))
			}),
		},
		Policy: panel.Policy[permissionRecord, U]{
			ViewAny: ability[U]("view permissions"),
			Create:  systemOnly[U](built, unlessCode[U](built, "create permissions")),
			View:    func(*permissionRecord) auth.Ability[U] { return ability[U]("view permissions") },
			Update:  systemRecord[permissionRecord, U](built, lockedAbility[permissionRecord, U](built, "update permissions", locked)),
			Delete:  systemRecord[permissionRecord, U](built, lockedAbility[permissionRecord, U](built, "delete permissions", locked)),
		},
		Defaults: func(context.Context, *U) (map[string]any, error) {
			return map[string]any{"guard_name": built.config.Guard}, nil
		},
		Title: func(record permissionRecord) string { return record.Name },
	}
}

func (built catalog) visibleRoles(ctx context.Context, query *model.Builder[roleRecord]) *model.Builder[roleRecord] {
	team := panel.TeamID(ctx)
	if team == "" {
		return query
	}
	if team == built.config.SystemTeam {
		return query.WhereEq("team_id", "")
	}

	return query.WhereIn("team_id", []string{"", team}).Where("name", "!=", built.config.SuperAdmin)
}

func (built catalog) owningTeam(ctx context.Context) string {
	team := panel.TeamID(ctx)
	if team == built.config.SystemTeam {
		return ""
	}

	return team
}

func (built catalog) permissionOptions(ctx context.Context) ([]panel.Option, error) {
	records, err := model.Query[permissionRecord]().WhereEq("guard_name", built.config.Guard).OrderBy("name").Get(ctx)
	if err != nil {
		return nil, err
	}
	names := make([]string, 0, len(records))
	for _, record := range records {
		names = append(names, record.Name)
	}

	options := []panel.Option{}
	for _, name := range built.generated {
		if slices.Contains(names, name) {
			options = append(options, panel.Option{Value: name, Label: built.labels[name], Group: built.groups[name]})
		}
	}
	for _, name := range names {
		if !slices.Contains(built.generated, name) {
			options = append(options, panel.Option{Value: name, Label: name, Group: "Other"})
		}
	}

	return options, nil
}

func (built catalog) rolePermissions(ctx context.Context, role roleRecord) ([]any, error) {
	names, err := built.roleGrantNames(ctx, role)
	if err != nil {
		return nil, err
	}
	values := make([]any, 0, len(names))
	for _, name := range names {
		values = append(values, name)
	}

	return values, nil
}

func (built catalog) roleGrantNames(ctx context.Context, role roleRecord) ([]string, error) {
	granted, err := spatie.From(ctx).RolePermissions(ctx, spatie.ID(role.ID), built.config.Guard)
	if err != nil {
		return nil, err
	}
	names := make([]string, 0, len(granted))
	for _, permission := range granted {
		names = append(names, permission.Name)
	}
	slices.Sort(names)

	return names, nil
}

func saveRolePermissions[U any](ctx context.Context, built catalog, role roleRecord, values []any) error {
	existing, err := built.roleGrantNames(ctx, role)
	if err != nil {
		return err
	}
	if err := checkGrant[U](ctx, built.config, "permissions", added(values, existing)); err != nil {
		return err
	}
	refs := make([]spatie.Ref, 0, len(values))
	for _, value := range values {
		refs = append(refs, spatie.Name(fmt.Sprint(value)))
	}

	return spatie.From(ctx).SyncRolePermissions(ctx, spatie.ID(role.ID), built.config.Guard, refs...)
}

func RolesField[M, U any](config Config) panel.Field {
	config = config.withDefaults()
	built := catalog{config: config}

	return panel.Checklist[M]("Roles", "roles", func(ctx context.Context) ([]panel.Option, error) {
		records, err := built.visibleRoles(ctx, model.Query[roleRecord]()).WhereEq("guard_name", config.Guard).OrderBy("name").Get(ctx)
		if err != nil {
			return nil, err
		}
		options := make([]panel.Option, 0, len(records))
		for _, record := range records {
			options = append(options, panel.Option{Value: record.Name, Label: record.Name})
		}

		return options, nil
	}, func(ctx context.Context, record M) ([]any, error) {
		subject, err := spatie.For(ctx, &record)
		if err != nil {
			return nil, err
		}
		names, err := subject.RoleNames(ctx)
		if err != nil {
			return nil, err
		}
		slices.Sort(names)
		values := make([]any, 0, len(names))
		for _, name := range names {
			values = append(values, name)
		}

		return values, nil
	}, func(ctx context.Context, record M, values []any) error {
		subject, err := spatie.For(ctx, &record)
		if err != nil {
			return err
		}
		existing, err := subject.RoleNames(ctx)
		if err != nil {
			return err
		}
		chosen := []string{}
		for _, value := range values {
			chosen = append(chosen, fmt.Sprint(value))
		}
		if err := checkSuperAdminChange[U](ctx, config, "roles", slices.Contains(existing, config.SuperAdmin), slices.Contains(chosen, config.SuperAdmin)); err != nil {
			return err
		}
		wanted := []string{}
		for _, name := range added(values, existing) {
			granted, err := spatie.From(ctx).RolePermissions(ctx, spatie.Name(name), config.Guard)
			if err != nil {
				return err
			}
			for _, permission := range granted {
				wanted = append(wanted, permission.Name)
			}
		}
		if err := checkGrant[U](ctx, config, "roles", wanted); err != nil {
			return err
		}
		refs := make([]spatie.Ref, 0, len(values))
		for _, value := range values {
			refs = append(refs, spatie.Name(fmt.Sprint(value)))
		}

		return subject.SyncRoles(ctx, refs...)
	})
}
