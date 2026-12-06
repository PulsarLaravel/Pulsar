package models

import (
	"fmt"
	"time"

	"go.laravel.com/db"
)

type OpeningHours map[string][]string

type Location struct {
	ID                 int64                      `json:"id"`
	CompanyID          int64                      `json:"company_id"`
	Name               string                     `json:"name"`
	Address            string                     `json:"address"`
	City               string                     `json:"city"`
	Timezone           string                     `json:"timezone"`
	Phone              string                     `json:"phone"`
	OpeningHours       db.JSON[OpeningHours]      `json:"opening_hours"`
	PickupInstructions db.JSON[map[string]string] `json:"pickup_instructions" db:",default"`
	CreatedAt          time.Time                  `json:"created_at"`
	UpdatedAt          time.Time                  `json:"updated_at"`

	Company  *Company  `json:"company,omitzero" model:"belongs_to"`
	Vehicles []Vehicle `json:"vehicles,omitzero" model:"has_many"`
	Drivers  []Driver  `json:"drivers,omitzero" model:"has_many"`
}

func (*Location) TranslatableAttributes() []string {
	return []string{"pickup_instructions"}
}

func (location *Location) TranslationAttribute(column string) (any, error) {
	if column != "pickup_instructions" {
		return nil, fmt.Errorf("unknown translatable column %s", column)
	}
	translations := make(map[string]any, len(location.PickupInstructions.V))
	for locale, text := range location.PickupInstructions.V {
		translations[locale] = text
	}

	return translations, nil
}

func (location *Location) SetTranslationAttribute(column string, value any) error {
	if column != "pickup_instructions" {
		return fmt.Errorf("unknown translatable column %s", column)
	}
	translations, _ := value.(map[string]any)
	location.PickupInstructions.V = make(map[string]string, len(translations))
	for locale, text := range translations {
		if typed, ok := text.(string); ok {
			location.PickupInstructions.V[locale] = typed
		}
	}

	return nil
}
