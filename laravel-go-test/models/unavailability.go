package models

import "time"

// Unavailable is a model that can be taken out of rotation: a *Car or a *Driver.
type Unavailable interface{ unavailable() }

type Unavailability struct {
	ID              int64     `json:"id"`
	UnavailableType string    `json:"unavailable_type"`
	UnavailableID   int64     `json:"unavailable_id"`
	StartsAt        time.Time `json:"starts_at"`
	EndsAt          time.Time `json:"ends_at"`
	Reason          string    `json:"reason"`
	Notes           string    `json:"notes"`
	CreatedAt       time.Time `json:"created_at"`
	UpdatedAt       time.Time `json:"updated_at"`

	Unavailable Unavailable `json:"unavailable,omitzero" model:"morph_to"`
}
