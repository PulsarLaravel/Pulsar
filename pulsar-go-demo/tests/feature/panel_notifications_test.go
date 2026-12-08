package feature_test

import (
	"context"
	"encoding/json"
	"fmt"
	"net/url"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"go.laravel.com/broadcasttest"
	"go.laravel.com/db"
	"go.laravel.com/laraveltest"
	"go.laravel.com/notification"
	"go.laravel.com/web"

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

	if err := panel.Notify(client.Context(), &admin, panel.Message{Text: "Hello"}); err != nil {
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

func TestNotifyDeliversThroughThePanelChannel(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	if err := panel.Notify(client.Context(), &admin, panel.Message{Text: "Via Notify", Icon: "star"}); err != nil {
		t.Fatal(err)
	}

	rows := storedNotifications(t, client.Context())
	if len(rows) != 1 || rows[0].Message != "Via Notify" || rows[0].Icon != "star" || rows[0].UserID != strconv.FormatInt(admin.ID, 10) {
		t.Fatalf("rows = %+v", rows)
	}
}

type notificationList struct {
	Unread        int              `json:"unread"`
	Notifications []map[string]any `json:"notifications"`
}

func sendMany(t *testing.T, client *laraveltest.Client, user panel.NotificationReceiver, count int) {
	t.Helper()
	for i := 1; i <= count; i++ {
		if err := panel.Notify(client.Context(), user, panel.Message{Text: fmt.Sprintf("Notice %d", i)}); err != nil {
			t.Fatal(err)
		}
	}
}

func listNotifications(t *testing.T, client *laraveltest.Client) notificationList {
	t.Helper()
	var list notificationList
	body := client.Get("/admin/notifications").AssertOK().Body
	if err := json.Unmarshal([]byte(body), &list); err != nil {
		t.Fatalf("list is not JSON: %v\n%s", err, body)
	}

	return list
}

func TestTheNotificationsPropCountsUnread(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	sendMany(t, client, &admin, 2)
	signedIn := client.ActingAs(&admin)

	first := listNotifications(t, signedIn).Notifications[0]["id"].(string)
	signedIn.Post("/admin/notifications/"+first+"/read", url.Values{}).AssertOK().AssertJSON(map[string]any{"unread": 1})

	withInertia(signedIn).Get("/admin").AssertOK().
		AssertProp("notifications", map[string]any{"url": "/admin/notifications", "channel": "panel.notifications." + strconv.FormatInt(admin.ID, 10), "unread": 1, "poll_seconds": 15})
}

func TestTheNotificationsPropIsNullForGuests(t *testing.T) {
	tests.New(t).Get("/admin/login").AssertOK().AssertProp("notifications", nil)
}

func TestTheListIsNewestFirstAndCapsAtFifty(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	sendMany(t, client, &admin, 51)

	list := listNotifications(t, client.ActingAs(&admin))

	if len(list.Notifications) != 50 || list.Unread != 51 {
		t.Fatalf("got %d notifications, unread %d; want 50 and 51", len(list.Notifications), list.Unread)
	}
	first := list.Notifications[0]
	if first["message"] != "Notice 51" || first["read"] != false || first["type"] != "info" || first["icon"] != "bell" || first["action"] != nil || first["team"] != nil {
		t.Fatalf("first = %v", first)
	}
	if created, _ := first["created_at"].(string); len(created) != len("2006-01-02T15:04:05Z") || created[len(created)-1] != 'Z' {
		t.Fatalf("created_at = %v", first["created_at"])
	}
}

func TestAnActionComesBackWithTheNotification(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	err := panel.Notify(client.Context(), &admin, panel.Message{Text: "Done", Action: &panel.NotificationAction{Label: "Open", URL: "/admin", NewTab: true}})
	if err != nil {
		t.Fatal(err)
	}

	got := listNotifications(t, client.ActingAs(&admin)).Notifications[0]["action"]

	want := map[string]any{"label": "Open", "url": "/admin", "new_tab": true}
	if fmt.Sprint(got) != fmt.Sprint(want) {
		t.Fatalf("action = %v, want %v", got, want)
	}
}

func TestAnotherUsersNotificationIs404(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	sendMany(t, client, &coordinator, 1)
	id := storedNotifications(t, client.Context())[0].ID
	signedIn := client.ActingAs(&admin)

	signedIn.Post("/admin/notifications/"+id+"/read", url.Values{}).AssertNotFound()
	signedIn.Delete("/admin/notifications/" + id).AssertNotFound()
	signedIn.Post("/admin/notifications/missing/read", url.Values{}).AssertNotFound()

	rows := storedNotifications(t, client.Context())
	if len(rows) != 1 || rows[0].ReadAt != nil {
		t.Fatalf("rows = %+v, want the coordinator's row untouched", rows)
	}
}

func TestMarkAllAndClearReachEveryRow(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	sendMany(t, client, &admin, 51)
	sendMany(t, client, &coordinator, 2)
	signedIn := client.ActingAs(&admin)

	signedIn.Post("/admin/notifications/read", url.Values{}).AssertOK().AssertJSON(map[string]any{"unread": 0})
	for _, row := range storedNotifications(t, client.Context()) {
		if row.UserID == strconv.FormatInt(admin.ID, 10) && row.ReadAt == nil {
			t.Fatalf("row %s is still unread", row.ID)
		}
		if row.UserID == strconv.FormatInt(coordinator.ID, 10) && row.ReadAt != nil {
			t.Fatalf("the coordinator's row %s was marked read", row.ID)
		}
	}

	signedIn.Delete("/admin/notifications").AssertOK().AssertJSON(map[string]any{"unread": 0})
	rows := storedNotifications(t, client.Context())
	if len(rows) != 2 || rows[0].UserID != strconv.FormatInt(coordinator.ID, 10) {
		t.Fatalf("rows = %d, want only the coordinator's 2", len(rows))
	}
}

func TestDeletingOneNotificationReturnsTheUnreadCount(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	sendMany(t, client, &admin, 2)
	signedIn := client.ActingAs(&admin)

	signedIn.Delete("/admin/notifications/" + storedNotifications(t, client.Context())[0].ID).AssertOK().AssertJSON(map[string]any{"unread": 1})
}

func TestTheTeamLabelIsResolvedAtReadTime(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) {
		options.Teams = func(*web.Request) ([]panel.Team, error) {
			return []panel.Team{{ID: "1", Label: "Acme Rentals"}}, nil
		}
	})
	broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	for _, team := range []string{"1", "99"} {
		if err := panel.Notify(client.Context(), &admin, panel.Message{Text: "Team " + team, Team: team}); err != nil {
			t.Fatal(err)
		}
	}

	list := listNotifications(t, client.ActingAs(&admin)).Notifications

	if fmt.Sprint(list[1]["team"]) != "map[id:1 label:Acme Rentals]" {
		t.Fatalf("reachable team = %v", list[1]["team"])
	}
	if list[0]["team"] != nil {
		t.Fatalf("unreachable team = %v, want null", list[0]["team"])
	}
}

func TestNotificationsOffHidesEverything(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) { options.Notifications(false) })
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	signedIn := client.ActingAs(&admin)

	withInertia(signedIn).Get("/admin").AssertOK().AssertProp("notifications", nil)
	signedIn.Get("/admin/notifications").AssertNotFound()
	signedIn.Post("/admin/notifications/read", url.Values{}).AssertStatus(404)
	if status := authorizeChannel(signedIn, "private-panel.notifications."+strconv.FormatInt(admin.ID, 10)); status != 403 {
		t.Fatalf("own channel = %d, want 403", status)
	}
}

func TestOnlyTheOwnerMayJoinTheirChannel(t *testing.T) {
	client, _ := liveClient(t)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	coordinator := fleetUser(t, client.Context(), "coordinator@acme.test")
	signedIn := client.ActingAs(&admin)

	if status := authorizeChannel(signedIn, "private-panel.notifications."+strconv.FormatInt(admin.ID, 10)); status != 200 {
		t.Fatalf("own channel = %d, want 200", status)
	}
	if status := authorizeChannel(signedIn, "private-panel.notifications."+strconv.FormatInt(coordinator.ID, 10)); status != 403 {
		t.Fatalf("another user's channel = %d, want 403", status)
	}
}

func TestPollingIntervalIsConfigurable(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) { options.NotificationPolling(30 * time.Second) })
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	withInertia(client.ActingAs(&admin)).Get("/admin").AssertOK().
		AssertProp("notifications", map[string]any{"url": "/admin/notifications", "channel": "panel.notifications." + strconv.FormatInt(admin.ID, 10), "unread": 0, "poll_seconds": 30})
}

func TestTheListOrderIsStableAndSortedByTimeThenID(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasttest.New(client)
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	sendMany(t, client, &admin, 20)
	signedIn := client.ActingAs(&admin)

	rows := storedNotifications(t, client.Context())
	slices.SortFunc(rows, func(a, b storedNotification) int {
		if c := b.CreatedAt.Compare(a.CreatedAt); c != 0 {
			return c
		}

		return strings.Compare(b.ID, a.ID)
	})
	want := []string{}
	for _, row := range rows {
		want = append(want, row.ID)
	}
	for range 2 {
		got := []string{}
		for _, item := range listNotifications(t, signedIn).Notifications {
			got = append(got, item["id"].(string))
		}
		if !slices.Equal(got, want) {
			t.Fatalf("order = %v, want %v", got, want)
		}
	}
}

func TestPollingBelowASecondIsRaisedToOne(t *testing.T) {
	client := clientWithPanel(t, func(options *panel.Options) { options.NotificationPolling(500 * time.Millisecond) })
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	withInertia(client.ActingAs(&admin)).Get("/admin").AssertOK().
		AssertProp("notifications", map[string]any{"url": "/admin/notifications", "channel": "panel.notifications." + strconv.FormatInt(admin.ID, 10), "unread": 0, "poll_seconds": 1})
}
