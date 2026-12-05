package admin

import (
	"context"
	"strconv"

	"go.laravel.com/date"
	"panel.local/panel"

	"app/models"
)

type AvailableCars struct {
	From       date.Date `json:"from" panel:"The first day the car is needed."`
	To         date.Date `json:"to" panel:"The last day the car is needed."`
	LocationID *int64    `json:"location_id" panel:"Only cars at this location."`
}

var FindAvailableCars = panel.Tool[AvailableCars, models.User]{
	Name:        "find_available_cars",
	Title:       "Find available cars",
	Description: "List the cars with no reservation or unavailability between two dates, optionally at one location.",
	ReadOnly:    true,
	Features:    []string{"cars", "reservations"},
	Handle:      findAvailableCars,
}

func Tools() []panel.ToolDefinition {
	return []panel.ToolDefinition{FindAvailableCars}
}

func findAvailableCars(ctx context.Context, _ *models.User, input AvailableCars) ([]panel.Block, error) {
	filters := map[string]string{"available_from": input.From.String(), "available_to": input.To.String()}
	if input.LocationID != nil {
		filters["location_id"] = strconv.FormatInt(*input.LocationID, 10)
	}
	records, err := panel.SearchRecords(ctx, Cars, "", filters, 1)
	if err != nil {
		return nil, err
	}

	return []panel.Block{records}, nil
}
