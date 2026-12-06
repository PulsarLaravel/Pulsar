package models

import "time"

type Vehicle struct {
	ID           int64     `json:"id"`
	LocationID   int64     `json:"location_id"`
	Year         int64     `json:"year"`
	Make         string    `json:"make"`
	Model        string    `json:"model"`
	VIN          string    `json:"vin" db:"vin"`
	LicensePlate string    `json:"license_plate"`
	Color        string    `json:"color" db:",default"`
	Mileage      int64     `json:"mileage" db:",default"`
	FuelType     string    `json:"fuel_type"`
	Seats        int64     `json:"seats" db:",default"`
	Status       string    `json:"status" db:",default"`
	Notes        string    `json:"notes" db:",default"`
	CreatedAt    time.Time `json:"created_at"`
	UpdatedAt    time.Time `json:"updated_at"`

	Location         *Location        `json:"location,omitzero" model:"belongs_to"`
	Reservations     []Reservation    `json:"reservations,omitzero" model:"has_many"`
	Unavailabilities []Unavailability `json:"unavailabilities,omitzero" model:"morph_many,name=unavailable"`
}

func (*Vehicle) unavailable() {}
