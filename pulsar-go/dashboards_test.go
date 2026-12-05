package panel_test

import (
	"context"
	"testing"
	"time"

	"go.laravel.com/model"

	"panel.local/panel"
)

type visit struct {
	ID        int64
	ArrivedAt time.Time `db:"arrived_at"`
	Kind      string    `db:"kind"`
	Note      string    `db:"note"`
}

var visits = panel.Resource[visit, operator]{
	Key:  "visits",
	Name: "Visit",
	Fields: []panel.Field{
		panel.DateTime("Arrived", "arrived_at"),
		panel.Badge("Kind", "kind").Map(map[string]string{"walk-in": "info", "booked": "success"}),
		panel.Text("Note", "note"),
	},
}

func countVisits(context.Context, *operator, *model.Builder[visit], panel.Period) (int, error) {
	return 0, nil
}

func expectBootError(t *testing.T, dashboard panel.Dashboard, want string) {
	t.Helper()
	err := dashboard.Validate()
	if err == nil || err.Error() != want {
		t.Fatalf("Validate() = %v, want %q", err, want)
	}
}

func TestDashboardKeyMustBeURLSafe(t *testing.T) {
	expectBootError(t, panel.Dashboard{Key: "Front Desk", Label: "Front desk"},
		`panel: dashboard key "Front Desk" must start with a lowercase letter and use only lowercase letters, digits and dashes`)
}

func TestMetricKeyMustBeURLSafe(t *testing.T) {
	expectBootError(t, panel.Dashboard{Key: "desk", Label: "Desk", Metrics: []panel.Metric{panel.ValueMetric("All Visits", "Visits", visits, countVisits)}},
		`panel: metric key "All Visits" on dashboard "desk" must start with a lowercase letter and use only lowercase letters, digits and dashes`)
}

func TestDuplicateMetricKeysFailBoot(t *testing.T) {
	expectBootError(t, panel.Dashboard{Key: "desk", Label: "Desk", Metrics: []panel.Metric{
		panel.ValueMetric("visits", "Visits", visits, countVisits),
		panel.ValueMetric("visits", "Visits again", visits, countVisits),
	}}, `panel: two metrics on dashboard "desk" use the key "visits"`)
}

func TestTrendNeedsRanges(t *testing.T) {
	expectBootError(t, panel.Dashboard{Key: "desk", Label: "Desk", Metrics: []panel.Metric{panel.TrendMetric("arrivals", "Arrivals", visits, "arrived_at")}},
		`panel: metric "arrivals" on dashboard "desk" needs at least one range`)
}

func TestRangesMustBeBetweenOneAndAYear(t *testing.T) {
	expectBootError(t, panel.Dashboard{Key: "desk", Label: "Desk", Metrics: []panel.Metric{panel.ValueMetric("visits", "Visits", visits, countVisits).Ranges(7, 400)}},
		`panel: metric "visits" on dashboard "desk" has range 400; ranges must be between 1 and 365 days`)
}

func TestRangesMustNotRepeat(t *testing.T) {
	expectBootError(t, panel.Dashboard{Key: "desk", Label: "Desk", Metrics: []panel.Metric{panel.ValueMetric("visits", "Visits", visits, countVisits).Ranges(7, 7)}},
		`panel: metric "visits" on dashboard "desk" repeats range 7`)
}

func TestTrendColumnMustBeATime(t *testing.T) {
	expectBootError(t, panel.Dashboard{Key: "desk", Label: "Desk", Metrics: []panel.Metric{panel.TrendMetric("arrivals", "Arrivals", visits, "note").Ranges(7)}},
		`panel: metric "arrivals" on dashboard "desk" needs a time column, and "note" isn't one`)
}

func TestPartitionNeedsASelectOrBadgeField(t *testing.T) {
	expectBootError(t, panel.Dashboard{Key: "desk", Label: "Desk", Metrics: []panel.Metric{panel.PartitionMetric("notes", "Notes", visits, "note")}},
		`panel: metric "notes" on dashboard "desk" needs a Select or Badge field, and "note" isn't one`)
}

func TestAWellFormedDashboardPasses(t *testing.T) {
	dashboard := panel.Dashboard{Key: "desk", Label: "Desk", Metrics: []panel.Metric{
		panel.ValueMetric("visits", "Visits", visits, countVisits).Ranges(7, 30),
		panel.TrendMetric("arrivals", "Arrivals", visits, "arrived_at").Ranges(7),
		panel.PartitionMetric("kinds", "Kinds", visits, "kind"),
	}}

	if err := dashboard.Validate(); err != nil {
		t.Fatalf("Validate() = %v", err)
	}
}

func TestDuplicateDashboardKeysFailBoot(t *testing.T) {
	err := panel.ValidateDashboards([]panel.Dashboard{{Key: "desk", Label: "Desk"}, {Key: "desk", Label: "Desk again"}})
	if err == nil || err.Error() != `panel: two dashboards use the key "desk"` {
		t.Fatalf("ValidateDashboards() = %v, want the duplicate-dashboard error", err)
	}
}
