package admin

import (
	"context"
	"strconv"

	"go.laravel.com/date"
	"panel.local/panel"

	"app/models"
)

type AvailableVehicles struct {
	From       date.Date `json:"from" panel:"The first day the vehicle is needed."`
	To         date.Date `json:"to" panel:"The last day the vehicle is needed."`
	LocationID *int64    `json:"location_id" panel:"Only vehicles at this location."`
}

var FindAvailableVehicles = panel.Tool[AvailableVehicles, models.User]{
	Name:        "find_available_vehicles",
	Title:       "Find available vehicles",
	Description: "List the vehicles with no reservation or unavailability between two dates, optionally at one location.",
	ReadOnly:    true,
	Features:    []string{"vehicles", "reservations"},
	Handle:      findAvailableVehicles,
}

func Tools() []panel.ToolDefinition {
	return []panel.ToolDefinition{FindAvailableVehicles}
}

func findAvailableVehicles(ctx context.Context, _ *models.User, input AvailableVehicles) ([]panel.Block, error) {
	filters := map[string]string{"available_from": input.From.String(), "available_to": input.To.String()}
	if input.LocationID != nil {
		filters["location_id"] = strconv.FormatInt(*input.LocationID, 10)
	}
	records, err := panel.SearchRecords(ctx, Vehicles, "", filters, 1)
	if err != nil {
		return nil, err
	}

	return []panel.Block{records}, nil
}
