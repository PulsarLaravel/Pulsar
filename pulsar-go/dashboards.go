package panel

import (
	"context"
	"fmt"
	"net/url"
	"reflect"
	"slices"
	"strconv"
	"time"

	"go.laravel.com/auth"
	"go.laravel.com/date"
	"go.laravel.com/model"
)

const maxRangeDays = 365

const dayLayout = "2006-01-02"

type Dashboard struct {
	Key     string
	Label   string
	Icon    string
	Metrics []Metric

	static bool
}

type Metric interface {
	metricKey() string
	validate(dashboard string) error
	payload(ctx context.Context, params url.Values) (map[string]any, bool, error)
}

type Period struct {
	Start time.Time
	End   time.Time
}

type Bar struct {
	Label  string
	Value  int
	Target int
}

type metricBase struct {
	key    string
	label  string
	ranges []int
}

func (base metricBase) metricKey() string {
	return base.key
}

func (base metricBase) validateRanges(dashboard string) error {
	seen := map[int]bool{}
	for _, days := range base.ranges {
		if days < 1 || days > maxRangeDays {
			return fmt.Errorf("panel: metric %q on dashboard %q has range %d; ranges must be between 1 and %d days", base.key, dashboard, days, maxRangeDays)
		}
		if seen[days] {
			return fmt.Errorf("panel: metric %q on dashboard %q repeats range %d", base.key, dashboard, days)
		}
		seen[days] = true
	}

	return nil
}

func (base metricBase) chosenRange(params url.Values) int {
	if len(base.ranges) == 0 {
		return 0
	}
	days, err := strconv.Atoi(params.Get("range_" + base.key))
	if err == nil && slices.Contains(base.ranges, days) {
		return days
	}

	return base.ranges[0]
}

func (base metricBase) describe(kind string) map[string]any {
	return map[string]any{"key": base.key, "label": base.label, "kind": kind}
}

func (base metricBase) rangeOptions() []map[string]any {
	options := make([]map[string]any, 0, len(base.ranges))
	for _, days := range base.ranges {
		label := fmt.Sprintf("Last %d days", days)
		if days == 1 {
			label = "Today"
		}
		options = append(options, map[string]any{"value": days, "label": label})
	}

	return options
}

func periodOf(ctx context.Context, days int) Period {
	now := date.Now(ctx).UTC()
	today := time.Date(now.Year(), now.Month(), now.Day(), 0, 0, 0, 0, time.UTC)

	return Period{Start: today.AddDate(0, 0, 1-days), End: today.AddDate(0, 0, 1)}
}

func (period Period) previous() Period {
	return Period{Start: period.Start.Add(period.Start.Sub(period.End)), End: period.Start}
}

func (res Resource[M, U]) metricQuery(ctx context.Context) (*model.Builder[M], bool, error) {
	if res.Policy.ViewAny == nil {
		return nil, false, nil
	}
	allowed, err := auth.Can(ctx, res.Policy.ViewAny)
	if err != nil || !allowed {
		return nil, false, err
	}
	query, err := res.scoped(ctx)

	return query, err == nil, err
}

type ValueCard[M, U any] struct {
	metricBase
	resource Resource[M, U]
	compute  func(ctx context.Context, as *U, query *model.Builder[M], period Period) (int, error)
}

func ValueMetric[M, U any](key, label string, resource Resource[M, U], compute func(ctx context.Context, as *U, query *model.Builder[M], period Period) (int, error)) *ValueCard[M, U] {
	return &ValueCard[M, U]{metricBase: metricBase{key: key, label: label}, resource: resource, compute: compute}
}

func (card *ValueCard[M, U]) Ranges(days ...int) *ValueCard[M, U] {
	card.ranges = days

	return card
}

func (card *ValueCard[M, U]) validate(dashboard string) error {
	if card.compute == nil {
		return fmt.Errorf("panel: metric %q on dashboard %q has no function", card.key, dashboard)
	}

	return card.validateRanges(dashboard)
}

func (card *ValueCard[M, U]) payload(ctx context.Context, params url.Values) (map[string]any, bool, error) {
	days := card.chosenRange(params)
	period := periodOf(ctx, max(days, 1))
	current, visible, err := card.count(ctx, period)
	if err != nil || !visible {
		return nil, false, err
	}

	payload := card.describe("value")
	payload["value"] = current
	payload["ranges"] = card.rangeOptions()
	payload["previous"] = nil
	payload["range"] = nil
	if days == 0 {
		return payload, true, nil
	}
	previous, _, err := card.count(ctx, period.previous())
	if err != nil {
		return nil, false, err
	}
	payload["previous"] = previous
	payload["range"] = days

	return payload, true, nil
}

func (card *ValueCard[M, U]) count(ctx context.Context, period Period) (int, bool, error) {
	query, visible, err := card.resource.metricQuery(ctx)
	if err != nil || !visible {
		return 0, false, err
	}
	value, err := card.compute(ctx, auth.User[U](ctx), query, period)

	return value, true, err
}

type TrendCard[M, U any] struct {
	metricBase
	resource Resource[M, U]
	column   string
}

func TrendMetric[M, U any](key, label string, resource Resource[M, U], column string) *TrendCard[M, U] {
	return &TrendCard[M, U]{metricBase: metricBase{key: key, label: label}, resource: resource, column: column}
}

func (card *TrendCard[M, U]) Ranges(days ...int) *TrendCard[M, U] {
	card.ranges = days

	return card
}

var timeTypes = []reflect.Type{reflect.TypeFor[time.Time](), reflect.TypeFor[*time.Time](), reflect.TypeFor[date.Date](), reflect.TypeFor[*date.Date]()}

func (card *TrendCard[M, U]) validate(dashboard string) error {
	if len(card.ranges) == 0 {
		return fmt.Errorf("panel: metric %q on dashboard %q needs at least one range", card.key, dashboard)
	}
	index, ok := columnsOf[M]()[card.column]
	if !ok || !slices.Contains(timeTypes, reflect.TypeFor[M]().FieldByIndex(index).Type) {
		return fmt.Errorf("panel: metric %q on dashboard %q needs a time column, and %q isn't one", card.key, dashboard, card.column)
	}

	return card.validateRanges(dashboard)
}

func (card *TrendCard[M, U]) payload(ctx context.Context, params url.Values) (map[string]any, bool, error) {
	query, visible, err := card.resource.metricQuery(ctx)
	if err != nil || !visible {
		return nil, false, err
	}
	days := card.chosenRange(params)
	period := periodOf(ctx, days)
	records, err := query.
		WhereDate(card.column, ">=", period.Start.Format(dayLayout)).
		WhereDate(card.column, "<", period.End.Format(dayLayout)).
		Get(ctx)
	if err != nil {
		return nil, false, err
	}

	counts := map[string]int{}
	index := columnsOf[M]()[card.column]
	for _, record := range records {
		if day, ok := dayOf(reflect.ValueOf(record).FieldByIndex(index).Interface()); ok {
			counts[day]++
		}
	}
	points := make([]map[string]any, 0, days)
	var total int
	for day := period.Start; day.Before(period.End); day = day.AddDate(0, 0, 1) {
		label := day.Format(dayLayout)
		points = append(points, map[string]any{"date": label, "value": counts[label]})
		total += counts[label]
	}

	payload := card.describe("trend")
	payload["points"] = points
	payload["total"] = total
	payload["range"] = days
	payload["ranges"] = card.rangeOptions()

	return payload, true, nil
}

func dayOf(value any) (string, bool) {
	switch moment := value.(type) {
	case time.Time:
		return moment.UTC().Format(dayLayout), true
	case *time.Time:
		if moment == nil {
			return "", false
		}

		return moment.UTC().Format(dayLayout), true
	case date.Date:
		return moment.String(), true
	case *date.Date:
		if moment == nil {
			return "", false
		}

		return moment.String(), true
	}

	return "", false
}

type PartitionCard[M, U any] struct {
	metricBase
	resource  Resource[M, U]
	attribute string
}

func PartitionMetric[M, U any](key, label string, resource Resource[M, U], attribute string) *PartitionCard[M, U] {
	return &PartitionCard[M, U]{metricBase: metricBase{key: key, label: label}, resource: resource, attribute: attribute}
}

func (card *PartitionCard[M, U]) field() (Field, bool) {
	for _, field := range card.resource.Fields {
		if field.attribute == card.attribute && (field.component == "select" || field.component == "badge") {
			return field, true
		}
	}

	return Field{}, false
}

func (card *PartitionCard[M, U]) validate(dashboard string) error {
	if _, ok := card.field(); !ok {
		return fmt.Errorf("panel: metric %q on dashboard %q needs a Select or Badge field, and %q isn't one", card.key, dashboard, card.attribute)
	}

	return nil
}

func (card *PartitionCard[M, U]) payload(ctx context.Context, _ url.Values) (map[string]any, bool, error) {
	field, _ := card.field()
	options, err := field.filterOptions()(ctx)
	if err != nil {
		return nil, false, err
	}

	parts := []map[string]any{}
	for _, option := range options {
		query, visible, err := card.resource.metricQuery(ctx)
		if err != nil || !visible {
			return nil, false, err
		}
		count, err := query.WhereEq(card.attribute, option.Value).Count(ctx)
		if err != nil {
			return nil, false, err
		}
		if count > 0 {
			parts = append(parts, map[string]any{"value": option.Value, "label": option.Label, "count": count})
		}
	}
	if _, visible, err := card.resource.metricQuery(ctx); err != nil || !visible {
		return nil, false, err
	}

	payload := card.describe("partition")
	payload["slices"] = parts

	return payload, true, nil
}

type ProgressCard[M, U any] struct {
	metricBase
	resource Resource[M, U]
	compute  func(ctx context.Context, as *U, query *model.Builder[M]) ([]Bar, error)
}

func ProgressMetric[M, U any](key, label string, resource Resource[M, U], compute func(ctx context.Context, as *U, query *model.Builder[M]) ([]Bar, error)) *ProgressCard[M, U] {
	return &ProgressCard[M, U]{metricBase: metricBase{key: key, label: label}, resource: resource, compute: compute}
}

func (card *ProgressCard[M, U]) validate(dashboard string) error {
	if card.compute == nil {
		return fmt.Errorf("panel: metric %q on dashboard %q has no function", card.key, dashboard)
	}

	return nil
}

func (card *ProgressCard[M, U]) payload(ctx context.Context, _ url.Values) (map[string]any, bool, error) {
	query, visible, err := card.resource.metricQuery(ctx)
	if err != nil || !visible {
		return nil, false, err
	}
	bars, err := card.compute(ctx, auth.User[U](ctx), query)
	if err != nil {
		return nil, false, err
	}

	described := make([]map[string]any, 0, len(bars))
	for _, bar := range bars {
		described = append(described, map[string]any{"label": bar.Label, "value": bar.Value, "target": bar.Target})
	}
	payload := card.describe("progress")
	payload["bars"] = described

	return payload, true, nil
}

func (dashboard Dashboard) Validate() error {
	if !resourceKey.MatchString(dashboard.Key) {
		return fmt.Errorf("panel: dashboard key %q must start with a lowercase letter and use only lowercase letters, digits and dashes", dashboard.Key)
	}
	seen := map[string]bool{}
	for _, metric := range dashboard.Metrics {
		key := metric.metricKey()
		if !resourceKey.MatchString(key) {
			return fmt.Errorf("panel: metric key %q on dashboard %q must start with a lowercase letter and use only lowercase letters, digits and dashes", key, dashboard.Key)
		}
		if seen[key] {
			return fmt.Errorf("panel: two metrics on dashboard %q use the key %q", dashboard.Key, key)
		}
		seen[key] = true
		if err := metric.validate(dashboard.Key); err != nil {
			return err
		}
	}

	return nil
}

func ValidateDashboards(dashboards []Dashboard) error {
	seen := map[string]bool{}
	for _, dashboard := range dashboards {
		if err := dashboard.Validate(); err != nil {
			return err
		}
		if seen[dashboard.Key] {
			return fmt.Errorf("panel: two dashboards use the key %q", dashboard.Key)
		}
		seen[dashboard.Key] = true
	}

	return nil
}

func (dashboard Dashboard) metrics(ctx context.Context, params url.Values) ([]map[string]any, error) {
	metrics := []map[string]any{}
	for _, metric := range dashboard.Metrics {
		payload, visible, err := metric.payload(ctx, params)
		if err != nil {
			return nil, err
		}
		if visible {
			metrics = append(metrics, payload)
		}
	}

	return metrics, nil
}
