package models

import "time"

type Reservation struct {
	ID               int64      `json:"id"`
	UserID           int64      `json:"user_id"`
	VehicleID        int64      `json:"vehicle_id"`
	DriverID         *int64     `json:"driver_id"`
	StartsAt         time.Time  `json:"starts_at"`
	EndsAt           time.Time  `json:"ends_at"`
	Status           string     `json:"status"`
	FlightNumber     *string    `json:"flight_number"`
	ArrivalAt        *time.Time `json:"arrival_at"`
	CheckOutAt       *time.Time `json:"check_out_at"`
	CheckOutOdometer *int64     `json:"check_out_odometer"`
	CheckOutFuel     *int64     `json:"check_out_fuel"`
	CheckOutNotes    string     `json:"check_out_notes"`
	CheckInAt        *time.Time `json:"check_in_at"`
	CheckInOdometer  *int64     `json:"check_in_odometer"`
	CheckInFuel      *int64     `json:"check_in_fuel"`
	CheckInNotes     string     `json:"check_in_notes"`
	DamageReport     *string    `json:"damage_report"`
	CreatedAt        time.Time  `json:"created_at"`
	UpdatedAt        time.Time  `json:"updated_at"`

	User    *User    `json:"user,omitzero" model:"belongs_to"`
	Vehicle *Vehicle `json:"vehicle,omitzero" model:"belongs_to"`
	Driver  *Driver  `json:"driver,omitzero" model:"belongs_to"`
}
