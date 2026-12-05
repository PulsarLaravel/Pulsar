package fleet

import (
	"encoding/json"
	"strings"

	openinghours "github.com/spatie/opening-hours-go"

	"app/models"
)

func parseHours(location models.Location) (*openinghours.OpeningHours, error) {
	definition := weekOf(location)
	definition["timezone"] = location.Timezone

	return parseDefinition(definition)
}

func weekOf(location models.Location) map[string]any {
	definition := map[string]any{}
	for day, ranges := range location.OpeningHours.V {
		definition[day] = ranges
	}

	return definition
}

func parseDefinition(definition map[string]any) (*openinghours.OpeningHours, error) {
	encoded, err := json.Marshal(definition)
	if err != nil {
		return nil, err
	}

	return openinghours.ParseJSON(encoded)
}

func HoursSummary(location models.Location) (any, error) {
	if len(location.OpeningHours.V) == 0 {
		return nil, nil
	}
	hours, err := parseDefinition(weekOf(location))
	if err != nil {
		return nil, err
	}

	groups := []string{}
	for _, group := range hours.ForWeekConsecutiveDays() {
		groups = append(groups, dayRun(group)+" "+dayHours(group.Hours))
	}

	return strings.Join(groups, "; "), nil
}

func dayRun(group openinghours.WeekGroup) string {
	first := group.Days[0].String()[:3]
	if len(group.Days) == 1 {
		return first
	}

	return first + "–" + group.Days[len(group.Days)-1].String()[:3]
}

func dayHours(day openinghours.Day) string {
	if day.IsEmpty() {
		return "closed"
	}
	ranges := []string{}
	for _, timeRange := range day.Ranges() {
		ranges = append(ranges, timeRange.String())
	}

	return strings.Join(ranges, ", ")
}
