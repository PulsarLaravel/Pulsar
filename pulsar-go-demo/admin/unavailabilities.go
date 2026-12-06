package admin

import (
	"context"
	"strings"

	"go.laravel.com/model"

	"panel.local/panel"

	"app/models"
	"app/policies"
)

const companyUnavailabilities = `((unavailable_type = 'vehicle' AND unavailable_id IN (SELECT vehicles.id FROM vehicles JOIN locations ON locations.id = vehicles.location_id WHERE locations.company_id = ?))` +
	` OR (unavailable_type = 'driver' AND unavailable_id IN (SELECT drivers.id FROM drivers JOIN locations ON locations.id = drivers.location_id WHERE locations.company_id = ?)))`

var Unavailabilities = panel.Resource[models.Unavailability, models.User]{
	Key:   "unavailabilities",
	Label: "Unavailabilities",
	Group: "Fleet",
	Icon:  "calendar-x",
	Name:  "Unavailability",
	Fields: []panel.Field{
		panel.MorphTo("Applies to", "unavailable", panel.MorphType("vehicle", "vehicles"), panel.MorphType("driver", "drivers")),
		panel.Badge("Reason", "reason").Map(map[string]string{
			"maintenance": "warning",
			"cleaning":    "warning",
			"vacation":    "info",
			"sick":        "danger",
			"other":       "neutral",
		}),
		panel.DateTime("Starts", "starts_at").Filterable(),
		panel.DateTime("Ends", "ends_at"),
		panel.Text("Notes", "notes").HideFromIndex(),
	},
	Policy: panel.Policy[models.Unavailability, models.User]{
		ViewAny: policies.ViewAnyUnavailability(),
		View:    policies.ViewUnavailability,
	},
	Scope: unavailabilityScope,
	Title: func(unavailability models.Unavailability) string {
		reason := unavailability.Reason
		if reason != "" {
			reason = strings.ToUpper(reason[:1]) + reason[1:]
		}

		return reason + " " + unavailability.StartsAt.UTC().Format("2006-01-02")
	},
}

func unavailabilityScope(ctx context.Context, _ *models.User, query *model.Builder[models.Unavailability]) (*model.Builder[models.Unavailability], error) {
	company, scoped := policies.TeamCompany(ctx)
	if !scoped {
		return query, nil
	}

	return query.WhereRaw(companyUnavailabilities, company, company), nil
}
