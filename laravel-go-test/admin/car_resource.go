package admin

import (
	"panel.local/panel"

	"app/models"
	"app/policies"
)

var carPolicy = panel.Policy[models.Car, models.User]{
	View:   policies.ViewCar,
	Update: policies.UpdateCar,
}

var CarIdentity = panel.Resource[models.Car, models.User]{
	Name: "Car",
	Fields: []panel.Field{
		{Attribute: "year", Label: "Year", Kind: "number"},
		{Attribute: "make", Label: "Make", Kind: "text"},
		{Attribute: "model", Label: "Model", Kind: "text"},
		{Attribute: "vin", Label: "VIN", Kind: "text"},
		{Attribute: "license_plate", Label: "License plate", Kind: "text"},
	},
	Policy: carPolicy,
}

var Car = panel.Resource[models.Car, models.User]{
	Name: "Car",
	Fields: []panel.Field{
		{Attribute: "license_plate", Label: "License plate", Kind: "text"},
		{Attribute: "mileage", Label: "Mileage", Kind: "number"},
	},
	Policy: carPolicy,
}
