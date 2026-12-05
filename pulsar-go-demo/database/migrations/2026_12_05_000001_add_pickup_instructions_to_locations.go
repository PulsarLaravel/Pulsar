package migrations

import (
	"context"

	"go.laravel.com/schema"
)

func addPickupInstructionsToLocations(ctx context.Context) error {
	return schema.Alter(ctx, "locations", func(table *schema.Blueprint) {
		table.JSON("pickup_instructions").Default("{}")
	})
}
