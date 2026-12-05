package activity

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"slices"
	"strconv"
	"strings"
	"time"

	activitylog "github.com/spatie/laravel-activitylog-go"
	laravel "go.laravel.com"
	"go.laravel.com/auth"
	"go.laravel.com/db"
	"go.laravel.com/model"

	"panel.local/panel"
)

const Source = "ui"

var hidden = []string{"password", "remember_token"}

var bookkeeping = []string{"id", "created_at", "updated_at"}

var eventBadge = map[string]string{
	"created": "success",
	"updated": "info",
	"deleted": "danger",
	"run":     "neutral",
}

type Config[U any] struct {
	Users string
	Allow func(ctx context.Context, user *U) error
}

type Record struct {
	ID               int64     `db:"id"`
	LogName          string    `db:"log_name"`
	Description      string    `db:"description"`
	Event            string    `db:"event"`
	SubjectType      string    `db:"subject_type"`
	SubjectID        int64     `db:"subject_id"`
	CauserType       string    `db:"causer_type"`
	CauserID         int64     `db:"causer_id"`
	AttributeChanges document  `db:"attribute_changes"`
	Properties       document  `db:"properties"`
	CreatedAt        time.Time `db:"created_at"`
}

func (Record) TableName() string { return "panel_activity" }

type document struct{ value any }

func (doc *document) Scan(src any) error {
	var data []byte
	switch value := src.(type) {
	case string:
		data = []byte(value)
	case []byte:
		data = value
	case nil:
		doc.value = nil

		return nil
	default:
		return fmt.Errorf("panel: can't read activity JSON from %T", src)
	}
	decoder := json.NewDecoder(bytes.NewReader(data))
	decoder.UseNumber()

	return decoder.Decode(&doc.value)
}

var Migration = db.Migration{Name: "2026_12_04_100000_create_panel_activity_view", Run: func(ctx context.Context) error {
	_, err := db.Unprepared(ctx, `CREATE VIEW panel_activity AS
SELECT id, log_name, description, COALESCE(event, '') AS event,
       COALESCE(subject_type, '') AS subject_type,
       COALESCE(CAST(subject_id AS INTEGER), 0) AS subject_id,
       COALESCE(causer_type, '') AS causer_type,
       COALESCE(CAST(causer_id AS INTEGER), 0) AS causer_id,
       attribute_changes, properties, created_at
FROM activity_log`)

	return err
}}

func Install[U any](options *panel.Options, config Config[U]) error {
	for _, definition := range options.Resources {
		if definition.ResourceKey() == "activity" {
			return fmt.Errorf(`panel: a resource already uses the key "activity"`)
		}
	}
	if config.Users != "" && find(options.Resources, config.Users) == nil {
		return fmt.Errorf("panel: activity Users names %q, which isn't a resource", config.Users)
	}

	subjects := slices.Clone(options.Resources)
	options.Resources = append(options.Resources, Resource(config, subjects...))
	earlier := options.ActionRan
	options.ActionRan = func(ctx context.Context, key, action string, id any) error {
		if earlier != nil {
			if err := earlier(ctx, key, action, id); err != nil {
				return err
			}
		}

		return logAction(ctx, find(subjects, key), action, id)
	}

	return nil
}

func Spatie[U any]() func(*activitylog.Config) {
	return func(config *activitylog.Config) {
		config.CauserResolver = activitylog.AuthCauser[U](model.MorphName[U](), nil)
		config.DefaultExceptAttributes = append(config.DefaultExceptAttributes, hidden...)
		config.BeforeLogging = append(config.BeforeLogging, func(ctx context.Context, entry *activitylog.Activity) error {
			if !panel.InPanel(ctx) {
				return nil
			}
			if entry.Properties == nil {
				entry.Properties = activitylog.Attributes{}
			}
			entry.Properties["source"] = Source
			if source, tool := panel.ToolCall(ctx); source != "" {
				entry.Properties["source"] = source
				entry.Properties["tool"] = tool
				if conversation := panel.ToolConversation(ctx); conversation > 0 {
					entry.Properties["conversation"] = conversation
				}
			}

			return nil
		})
	}
}

func Observe[M, U any](definition panel.Resource[M, U]) []laravel.Listener {
	attributes := make([]string, 0, len(definition.Fields))
	for attribute := range definition.ColumnLabels() {
		if !slices.Contains(bookkeeping, attribute) && !slices.Contains(hidden, attribute) {
			attributes = append(attributes, attribute)
		}
	}
	slices.Sort(attributes)

	return activitylog.Observe(activitylog.Observer[M]{
		Snapshot: func(_ context.Context, record M, changes []model.Change) (activitylog.Snapshot, *activitylog.Snapshot, error) {
			values := definition.ColumnValues(record)
			current := activitylog.Snapshot{
				Reference:  activitylog.Reference{Type: definition.MorphName(), ID: fmt.Sprint(model.Keys([]M{record})[0])},
				Attributes: activitylog.Attributes(values),
			}
			previous := current
			previous.Attributes = activitylog.Attributes{}
			for attribute, value := range values {
				previous.Attributes[attribute] = value
			}
			for _, change := range changes {
				previous.Attributes[change.Column] = change.Old
			}

			return current, &previous, nil
		},
		Options: func(M) activitylog.LogOptions {
			options := activitylog.DefaultOptions()
			options.Attributes = attributes
			options.OnlyDirty = true
			options.LogEmpty = false

			return options
		},
	})
}

func Field() panel.Field {
	return panel.MorphMany("Activity", "activity", "activity", "subject")
}

func find(definitions []panel.ResourceDefinition, key string) panel.ResourceDefinition {
	for _, definition := range definitions {
		if definition.ResourceKey() == key {
			return definition
		}
	}

	return nil
}

func logAction(ctx context.Context, definition panel.ResourceDefinition, action string, id any) error {
	if definition == nil {
		return nil
	}
	label := action
	for _, info := range definition.ActionList() {
		if info.Key == action {
			label = info.Label
		}
	}
	_, err := activitylog.From(ctx).Activity().
		PerformedOn(activitylog.Reference{Type: definition.MorphName(), ID: fmt.Sprint(id)}).
		Event("run").
		WithProperty("action", action).
		Log(ctx, "Ran "+label)

	return err
}

func Resource[U any](config Config[U], subjects ...panel.ResourceDefinition) panel.Resource[Record, U] {
	types := make([]panel.MorphTypeMapping, 0, len(subjects))
	labels := make(map[string]map[string]string, len(subjects))
	for _, definition := range subjects {
		types = append(types, panel.MorphType(definition.MorphName(), definition.ResourceKey()))
		labels[definition.MorphName()] = definition.ColumnLabels()
	}
	fields := []panel.Field{
		panel.DateTime("When", "created_at"),
		panel.Badge("Event", "event").Map(eventBadge).Filterable(),
		panel.Text("Description", "description"),
		panel.MorphTo("Subject", "subject", types...),
	}
	if config.Users != "" {
		fields = append(fields, panel.BelongsTo("Causer", "causer_id", config.Users).Filterable())
	}
	fields = append(fields, panel.Computed(panel.Text("Changes", "changes"), func(record Record) any {
		return summarize(record.AttributeChanges.value, labels[record.SubjectType])
	}))

	allow := func(ctx context.Context, user *U) error {
		if config.Allow == nil {
			return nil
		}

		return config.Allow(ctx, user)
	}
	view := auth.Ability[U](allow)

	return panel.Resource[Record, U]{
		Key:    "activity",
		Label:  "Activity",
		Name:   "Activity",
		Group:  "Admin",
		Icon:   "history",
		Fields: fields,
		Policy: panel.Policy[Record, U]{
			ViewAny: view,
			View:    func(*Record) auth.Ability[U] { return view },
		},
		Scope: func(ctx context.Context, _ *U, query *model.Builder[Record]) (*model.Builder[Record], error) {
			return scope(ctx, subjects, query)
		},
		Title: func(record Record) string { return record.Description },
	}
}

func scope(ctx context.Context, subjects []panel.ResourceDefinition, query *model.Builder[Record]) (*model.Builder[Record], error) {
	visible := make(map[string]*db.Query, len(subjects))
	for _, definition := range subjects {
		ids, err := definition.ScopedIDs(ctx)
		if err != nil {
			return nil, err
		}
		visible[definition.MorphName()] = ids
	}

	return query.OrderByDesc("id").WhereGroup(func(group *model.Builder[Record]) *model.Builder[Record] {
		group = group.WhereRaw("1 = 0")
		for _, definition := range subjects {
			name := definition.MorphName()
			group = group.OrWhereGroup(func(inner *model.Builder[Record]) *model.Builder[Record] {
				return inner.WhereEq("subject_type", name).WhereIn("subject_id", visible[name])
			})
		}

		return group
	}), nil
}

func summarize(changes any, labels map[string]string) string {
	document, ok := changes.(map[string]any)
	if !ok {
		return ""
	}
	current, _ := document["attributes"].(map[string]any)
	old, _ := document["old"].(map[string]any)
	keys := make([]string, 0, len(current)+len(old))
	for key := range current {
		keys = append(keys, key)
	}
	for key := range old {
		if _, seen := current[key]; !seen {
			keys = append(keys, key)
		}
	}
	slices.Sort(keys)

	parts := make([]string, 0, len(keys))
	for _, key := range keys {
		label := labels[key]
		if label == "" {
			label = key
		}
		before, hadBefore := old[key]
		after, hasAfter := current[key]
		switch {
		case hadBefore && hasAfter:
			parts = append(parts, label+": "+display(before)+" → "+display(after))
		case hasAfter:
			parts = append(parts, label+": "+display(after))
		default:
			parts = append(parts, label+": "+display(before))
		}
	}

	return strings.Join(parts, "; ")
}

func display(value any) string {
	switch typed := value.(type) {
	case nil:
		return "empty"
	case string:
		if typed == "" {
			return "empty"
		}

		return typed
	case float64:
		return strconv.FormatFloat(typed, 'f', -1, 64)
	case json.Number:
		return typed.String()
	case bool:
		return strconv.FormatBool(typed)
	}

	return fmt.Sprint(value)
}
