package feature_test

import (
	"context"
	"strconv"
	"testing"
	"time"

	"go.laravel.com/broadcasttest"
	"go.laravel.com/db"
	"go.laravel.com/notification"

	"app/tests"
	"panel.local/panel"
)

type storedNotification struct {
	ID        string     `db:"id"`
	UserID    string     `db:"user_id"`
	Type      string     `db:"type"`
	Icon      string     `db:"icon"`
	Message   string     `db:"message"`
	TeamID    *string    `db:"team_id"`
	Label     *string    `db:"action_label"`
	URL       *string    `db:"action_url"`
	NewTab    bool       `db:"action_new_tab"`
	ReadAt    *time.Time `db:"read_at"`
	CreatedAt time.Time  `db:"created_at"`
}

func storedNotifications(t *testing.T, ctx context.Context) []storedNotification {
	t.Helper()
	rows, err := db.Table("panel_notifications").OrderBy("created_at").Get[storedNotification](ctx)
	if err != nil {
		t.Fatal(err)
	}

	return rows
}

func TestSendingAPanelNotificationStoresItForTheUser(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	err := notification.Send[panel.NotificationReceiver](client.Context(), panel.Notification{Message: panel.Message{
		Text:   "Export ready",
		Type:   "success",
		Action: &panel.NotificationAction{Label: "Download", URL: "/admin/exports/1", NewTab: true},
		Team:   "7",
	}}, &admin)
	if err != nil {
		t.Fatal(err)
	}

	rows := storedNotifications(t, client.Context())
	if len(rows) != 1 {
		t.Fatalf("rows = %d, want 1", len(rows))
	}
	row := rows[0]
	if row.UserID != strconv.FormatInt(admin.ID, 10) || row.Type != "success" || row.Icon != "bell" || row.Message != "Export ready" || row.TeamID == nil || *row.TeamID != "7" || row.Label == nil || *row.Label != "Download" || row.URL == nil || *row.URL != "/admin/exports/1" || !row.NewTab || row.ReadAt != nil || len(row.ID) != 36 || row.CreatedAt.IsZero() {
		t.Fatalf("row = %+v", row)
	}
}

func TestSendingPingsTheUsersChannelImmediately(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasts := broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	if err := notification.Send[panel.NotificationReceiver](client.Context(), panel.Notification{Message: panel.Message{Text: "Hello"}}, &admin); err != nil {
		t.Fatal(err)
	}

	sent := broadcasts.Named("panel.notified")
	if len(sent) != 1 {
		t.Fatalf("panel.notified = %d broadcasts, want 1", len(sent))
	}
	if sent[0].Queued {
		t.Fatal("panel.notified was queued, want it sent now")
	}
	if len(sent[0].Channels) != 1 || sent[0].Channels[0].String() != "private-panel.notifications."+strconv.FormatInt(admin.ID, 10) {
		t.Fatalf("channels = %v", sent[0].Channels)
	}
}

func TestAJavascriptActionURLIsRejected(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasts := broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	err := notification.Send[panel.NotificationReceiver](client.Context(), panel.Notification{Message: panel.Message{
		Text:   "Click me",
		Action: &panel.NotificationAction{Label: "Go", URL: "javascript:alert(1)"},
	}}, &admin)
	if err == nil {
		t.Fatal("Send returned nil, want an error")
	}
	if rows := storedNotifications(t, client.Context()); len(rows) != 0 {
		t.Fatalf("rows = %d, want 0", len(rows))
	}
	if sent := broadcasts.Named("panel.notified"); len(sent) != 0 {
		t.Fatalf("panel.notified = %d, want 0", len(sent))
	}
}

func TestAnUnknownTypeIsRejected(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	err := notification.Send[panel.NotificationReceiver](client.Context(), panel.Notification{Message: panel.Message{Text: "Loud", Type: "loud"}}, &admin)
	if err == nil {
		t.Fatal("Send returned nil, want an error")
	}
	if rows := storedNotifications(t, client.Context()); len(rows) != 0 {
		t.Fatalf("rows = %d, want 0", len(rows))
	}
}

func TestAnOmittedTypeStoresInfoWithoutAnAction(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	if err := notification.Send[panel.NotificationReceiver](client.Context(), panel.Notification{Message: panel.Message{Text: "Plain"}}, &admin); err != nil {
		t.Fatal(err)
	}

	rows := storedNotifications(t, client.Context())
	if len(rows) != 1 || rows[0].Type != "info" || rows[0].TeamID != nil || rows[0].Label != nil || rows[0].URL != nil || rows[0].NewTab {
		t.Fatalf("rows = %+v", rows)
	}
}
