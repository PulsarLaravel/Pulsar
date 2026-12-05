package migrations

import (
	"context"

	"go.laravel.com/schema"
)

func addPreferencesToUsers(ctx context.Context) error {
	return schema.Alter(ctx, "users", func(table *schema.Blueprint) {
		table.Text("preferences").Default("")
	})
}
