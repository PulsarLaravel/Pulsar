package models

import (
	"time"

	"go.laravel.com/date"
	"go.laravel.com/numeric"
)

type Driver struct {
	ID            int64           `json:"id"`
	LocationID    int64           `json:"location_id"`
	Name          string          `json:"name"`
	Phone         string          `json:"phone"`
	Email         string          `json:"email"`
	LicenseNumber string          `json:"license_number"`
	LicenseExpiry date.Date       `json:"license_expiry"`
	Rating        numeric.Decimal `json:"rating" db:",default"`
	Status        string          `json:"status" db:",default"`
	CreatedAt     time.Time       `json:"created_at"`
	UpdatedAt     time.Time       `json:"updated_at"`

	Location         *Location        `json:"location,omitzero" model:"belongs_to"`
	Reservations     []Reservation    `json:"reservations,omitzero" model:"has_many"`
	Unavailabilities []Unavailability `json:"unavailabilities,omitzero" model:"morph_many,name=unavailable"`
}

func (*Driver) unavailable() {}
