package migrations

import (
	"context"

	"go.laravel.com/schema"
)

func createFleetTables(ctx context.Context) error {
	steps := []func(context.Context) error{
		func(ctx context.Context) error {
			return schema.Create(ctx, "companies", func(table *schema.Blueprint) {
				table.ID()
				table.String("name")
				table.String("primary_contact").Default("")
				table.String("phone").Default("")
				table.String("website").Default("")
				table.Text("notes").Default("")
				table.Timestamps()
			})
		},
		func(ctx context.Context) error {
			return schema.Create(ctx, "locations", func(table *schema.Blueprint) {
				table.ID()
				table.ForeignID("company_id").Constrained().CascadeOnDelete()
				table.String("name")
				table.String("address")
				table.String("city")
				table.String("timezone")
				table.String("phone").Default("")
				table.JSON("opening_hours")
				table.Timestamps()
			})
		},
		func(ctx context.Context) error {
			return schema.Create(ctx, "cars", func(table *schema.Blueprint) {
				table.ID()
				table.ForeignID("location_id").Constrained().CascadeOnDelete()
				table.Integer("year")
				table.String("make")
				table.String("model")
				table.String("vin").Unique()
				table.String("license_plate").Unique()
				table.String("color").Default("")
				table.Integer("mileage").Default(0)
				table.String("fuel_type")
				table.Integer("seats").Default(4)
				table.String("status").Default("available")
				table.Text("notes").Default("")
				table.Timestamps()
			})
		},
		func(ctx context.Context) error {
			return schema.Create(ctx, "drivers", func(table *schema.Blueprint) {
				table.ID()
				table.ForeignID("location_id").Constrained().CascadeOnDelete()
				table.String("name")
				table.String("phone").Default("")
				table.String("email").Default("")
				table.String("license_number")
				table.Date("license_expiry")
				table.Decimal("rating", 3, 2).Default("5.00")
				table.String("status").Default("active")
				table.Timestamps()
			})
		},
		func(ctx context.Context) error {
			return schema.Alter(ctx, "users", func(table *schema.Blueprint) {
				table.ForeignID("company_id").Nullable().Constrained().NullOnDelete()
				table.Boolean("is_admin").Default(false)
				table.String("title").Default("")
				table.String("phone").Default("")
			})
		},
		func(ctx context.Context) error {
			return schema.Create(ctx, "reservations", func(table *schema.Blueprint) {
				table.ID()
				table.ForeignID("user_id").Constrained().CascadeOnDelete()
				table.ForeignID("car_id").Constrained().CascadeOnDelete()
				table.ForeignID("driver_id").Nullable().Constrained().NullOnDelete()
				table.Timestamp("starts_at")
				table.Timestamp("ends_at")
				table.String("status").Default("pending")
				table.String("flight_number").Nullable()
				table.Timestamp("arrival_at").Nullable()
				table.Timestamp("check_out_at").Nullable()
				table.Integer("check_out_odometer").Nullable()
				table.Integer("check_out_fuel").Nullable()
				table.Text("check_out_notes").Default("")
				table.Timestamp("check_in_at").Nullable()
				table.Integer("check_in_odometer").Nullable()
				table.Integer("check_in_fuel").Nullable()
				table.Text("check_in_notes").Default("")
				table.Text("damage_report").Nullable()
				table.Timestamps()

				table.Index("car_id", "starts_at")
				table.Index("driver_id", "starts_at")
			})
		},
		func(ctx context.Context) error {
			return schema.Create(ctx, "unavailabilities", func(table *schema.Blueprint) {
				table.ID()
				table.Morphs("unavailable")
				table.Timestamp("starts_at")
				table.Timestamp("ends_at")
				table.String("reason")
				table.Text("notes").Default("")
				table.Timestamps()
			})
		},
	}
	for _, step := range steps {
		if err := step(ctx); err != nil {
			return err
		}
	}
	return nil
}
