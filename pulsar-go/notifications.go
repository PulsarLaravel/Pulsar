package panel

import (
	"context"
	"errors"
	"fmt"
	"slices"
	"strings"
	"time"

	laravel "go.laravel.com"
	"go.laravel.com/broadcast"
	"go.laravel.com/db"
	"go.laravel.com/notification"
	"go.laravel.com/schema"
	"go.laravel.com/str"
)

const (
	notifiedEvent       = "panel.notified"
	defaultPollInterval = 15 * time.Second
	defaultNoticeIcon   = "bell"
	defaultNoticeType   = "info"
)

var noticeTypes = []string{"info", "success", "warning", "error"}

// NotificationReceiver is a user who can receive panel notifications. The
// returned id is the id the panel knows the signed-in user by.
type NotificationReceiver interface {
	PanelNotificationID() string
}

// NotificationAction is the link a notification offers.
type NotificationAction struct {
	Label  string
	URL    string
	NewTab bool
}

// Message is one panel notification. Type is info (the default), success,
// warning or error. Icon names a Lucide icon and defaults to bell.
type Message struct {
	Text   string
	Icon   string
	Type   string
	Action *NotificationAction
	Team   string
}

// Validate rejects an empty text, an unknown type and an action URL that is
// neither a path on this site nor an http(s) address.
func (m Message) Validate() error {
	if strings.TrimSpace(m.Text) == "" {
		return errors.New("panel: a notification needs text")
	}
	if m.Type != "" && !slices.Contains(noticeTypes, m.Type) {
		return fmt.Errorf("panel: notification type %q must be one of %s", m.Type, strings.Join(noticeTypes, ", "))
	}
	if m.Action == nil {
		return nil
	}
	if strings.TrimSpace(m.Action.Label) == "" {
		return errors.New("panel: a notification action needs a label")
	}
	if !safeActionURL(m.Action.URL) {
		return fmt.Errorf("panel: notification action URL %q must start with / or http(s)://", m.Action.URL)
	}

	return nil
}

// safeActionURL accepts a path on this site or an http(s) address. Browsers
// drop tabs and newlines and read a backslash as a slash, so those and any
// other control character are refused, as is a second leading slash.
func safeActionURL(url string) bool {
	for _, r := range url {
		if r == '\\' || r < 0x20 || r == 0x7f {
			return false
		}
	}
	if strings.HasPrefix(url, "/") {
		return !strings.HasPrefix(url, "//")
	}
	lower := strings.ToLower(url)

	return strings.HasPrefix(lower, "http://") || strings.HasPrefix(lower, "https://")
}

// Notification delivers a Message through the panel channel only:
//
//	notification.Send(ctx, panel.Notification{Message: panel.Message{Text: "Export ready"}}, &user)
type Notification struct {
	Message
}

func (n Notification) Messages(NotificationReceiver) (notification.Messages, error) {
	return notification.Messages{Channels: []any{n.Message}}, nil
}

// NotificationChannel stores a Message for the user and pings their browser.
var NotificationChannel = notification.NewChannel("panel", NotificationReceiver.PanelNotificationID, sendNotification)

func (options *Options) Notifications(on bool) {
	options.noNotifications = !on
}

func (options *Options) NotificationPolling(d time.Duration) {
	options.notificationPolling = d
}

var notificationMigration = db.Migration{Name: "2026_12_07_100000_create_panel_notifications_table", Run: func(ctx context.Context) error {
	return schema.Create(ctx, "panel_notifications", func(t *schema.Blueprint) {
		t.String("id").Primary()
		t.String("user_id").Index()
		t.String("team_id").Nullable()
		t.String("type")
		t.String("icon")
		t.Text("message")
		t.String("action_label").Nullable()
		t.String("action_url").Nullable()
		t.Boolean("action_new_tab").Default(false)
		t.Timestamp("read_at").Nullable()
		t.Timestamp("created_at")
		t.Index("user_id", "created_at")
	})
}}

func sendNotification(ctx context.Context, userID string, m Message) error {
	values := db.Values{
		"id":             str.UUID(),
		"user_id":        userID,
		"team_id":        nilIfEmpty(m.Team),
		"type":           cmpDefault(m.Type, defaultNoticeType),
		"icon":           cmpDefault(m.Icon, defaultNoticeIcon),
		"message":        m.Text,
		"action_label":   nil,
		"action_url":     nil,
		"action_new_tab": false,
		"read_at":        nil,
		"created_at":     time.Now().UTC(),
	}
	if m.Action != nil {
		values["action_label"] = m.Action.Label
		values["action_url"] = m.Action.URL
		values["action_new_tab"] = m.Action.NewTab
	}
	if err := db.Table("panel_notifications").Insert(ctx, values); err != nil {
		return err
	}
	if err := broadcast.SendNow(ctx, broadcast.Private("panel.notifications."+userID), notifiedEvent, map[string]any{}); err != nil {
		laravel.Report(ctx, err)
	}

	return nil
}

func cmpDefault(value, fallback string) string {
	if value == "" {
		return fallback
	}

	return value
}

func nilIfEmpty(value string) any {
	if value == "" {
		return nil
	}

	return value
}
