package models

import (
	"time"

	"go.laravel.com/db"
)

// OpeningHours maps lowercase weekday names to "HH:MM-HH:MM" ranges, in the location's timezone.
type OpeningHours map[string][]string

type Location struct {
	ID           int64                 `json:"id"`
	CompanyID    int64                 `json:"company_id"`
	Name         string                `json:"name"`
	Address      string                `json:"address"`
	City         string                `json:"city"`
	Timezone     string                `json:"timezone"`
	Phone        string                `json:"phone"`
	OpeningHours db.JSON[OpeningHours] `json:"opening_hours"`
	CreatedAt    time.Time             `json:"created_at"`
	UpdatedAt    time.Time             `json:"updated_at"`

	Company *Company `json:"company,omitzero" model:"belongs_to"`
	Cars    []Car    `json:"cars,omitzero" model:"has_many"`
	Drivers []Driver `json:"drivers,omitzero" model:"has_many"`
}
