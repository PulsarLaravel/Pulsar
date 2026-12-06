package seeders

import (
	"context"
	"time"

	laravel "go.laravel.com"
	"go.laravel.com/hash"
	"go.laravel.com/model"

	"app/models"
	"app/policies"
)

func seedDemoAdmin(ctx context.Context) error {
	if err := laravel.CallSeeder(ctx, "fleet"); err != nil {
		return err
	}

	return createDemoAdmin(ctx)
}

func createDemoAdmin(ctx context.Context) error {
	exists, err := model.Query[models.User]().WhereEq("email", "admin@example.com").Exists(ctx)
	if err != nil || exists {
		return err
	}
	password, err := hash.Make(ctx, "password")
	if err != nil {
		return err
	}
	verifiedAt := time.Now()

	admin := models.User{
		Name:            "Example Admin",
		Email:           "admin@example.com",
		Password:        password,
		Title:           "Super Admin",
		EmailVerifiedAt: &verifiedAt,
	}
	if err := model.Create(ctx, &admin); err != nil {
		return err
	}

	return assignRole(ctx, admin.Email, policies.SystemTeam, "super-admin")
}
