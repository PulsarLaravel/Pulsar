package models

import "time"

type Company struct {
	ID             int64     `json:"id"`
	Name           string    `json:"name"`
	PrimaryContact string    `json:"primary_contact"`
	Phone          string    `json:"phone"`
	Website        string    `json:"website"`
	Notes          string    `json:"notes"`
	CreatedAt      time.Time `json:"created_at"`
	UpdatedAt      time.Time `json:"updated_at"`

	Locations []Location `json:"locations,omitzero" model:"has_many"`
	Users     []User     `json:"users,omitzero" model:"has_many"`
}
