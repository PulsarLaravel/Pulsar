package seeders

import (
	"context"
	"time"

	laravel "go.laravel.com"
	"go.laravel.com/hash"
	"go.laravel.com/model"

	"app/models"
)

func seedDemoAdmin(ctx context.Context) error {
	if err := laravel.CallSeeder(ctx, "fleet"); err != nil {
		return err
	}

	password, err := hash.Make(ctx, "password")
	if err != nil {
		return err
	}
	verifiedAt := time.Now()

	return model.Create(ctx, &models.User{
		Name:            "Example Admin",
		Email:           "admin@example.com",
		Password:        password,
		IsAdmin:         true,
		Title:           "Super Admin",
		EmailVerifiedAt: &verifiedAt,
	})
}
