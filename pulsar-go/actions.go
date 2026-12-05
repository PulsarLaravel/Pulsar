package panel

import (
	"context"
	"errors"
	"fmt"
	"reflect"
	"strings"

	"go.laravel.com/auth"
	"go.laravel.com/date"
	"go.laravel.com/db"
	"go.laravel.com/validation"
	"go.laravel.com/web"
)

const maxActionRecords = 100

const shownFailures = 3

type Action[M, U any] struct {
	Key         string
	Label       string
	Fields      []Field
	Bulk        bool
	Destructive bool
	Confirm     string
	Can         func(ctx context.Context, as *U, record M) (bool, error)
	Run         func(ctx context.Context, as *U, record M, input Input) error
}

type Input struct {
	values map[string]any
	media  map[string][]any
}

func (input Input) Value(name string) any {
	return input.values[name]
}

func (input Input) Int(name string) int64 {
	number, _ := input.values[name].(int64)

	return number
}

func (input Input) Text(name string) string {
	text, _ := input.values[name].(string)

	return text
}

func (input Input) Date(name string) date.Date {
	day, _ := input.values[name].(date.Date)

	return day
}

type actionFailure struct {
	id     int64
	reason string
}

type actionOutcome struct {
	toast string
}

var actionInputTypes = map[string]reflect.Type{
	"text":   reflect.TypeFor[string](),
	"select": reflect.TypeFor[string](),
	"number": reflect.TypeFor[int64](),
	"date":   reflect.TypeFor[date.Date](),
}

func (res Resource[M, U]) validateActions() error {
	seen := make(map[string]bool, len(res.Actions))
	for _, action := range res.Actions {
		if !resourceKey.MatchString(action.Key) {
			return fmt.Errorf("panel: action key %q on %q must start with a lowercase letter and use only lowercase letters, digits and dashes", action.Key, res.Key)
		}
		if seen[action.Key] {
			return fmt.Errorf("panel: two actions on %q use the key %q", res.Key, action.Key)
		}
		seen[action.Key] = true
		if action.Run == nil {
			return fmt.Errorf("panel: action %q on %q has no Run", action.Key, res.Key)
		}
		for _, field := range action.Fields {
			if field.attribute == "ids" {
				return fmt.Errorf("panel: action %q on %q can't name a field \"ids\"", action.Key, res.Key)
			}
			if field.isMedia() {
				if err := res.checkActionMedia(action, field); err != nil {
					return err
				}
				continue
			}
			if _, ok := actionInputTypes[field.component]; !ok || field.translatable() {
				return fmt.Errorf("panel: action %q on %q can't ask for %q: only text, number, select, date and media fields can", action.Key, res.Key, field.attribute)
			}
			if field.component == "select" && field.options == nil {
				return fmt.Errorf("panel: action %q on %q select %q has no options", action.Key, res.Key, field.attribute)
			}
		}
	}

	return nil
}

func (res Resource[M, U]) checkActionMedia(action Action[M, U], field Field) error {
	if action.Bulk {
		return fmt.Errorf("panel: bulk action %q on %q can't have media field %q", action.Key, res.Key, field.attribute)
	}
	for _, listed := range res.Fields {
		if listed.attribute == field.attribute && listed.isMedia() {
			return nil
		}
	}

	return fmt.Errorf("panel: action %q on %q has media field %q that isn't a media field of the resource", action.Key, res.Key, field.attribute)
}

func (res Resource[M, U]) actionMediaField(key, attribute string) (Field, bool) {
	action, found := res.actionByKey(key)
	if !found {
		return Field{}, false
	}
	for _, field := range action.Fields {
		if field.attribute == attribute && field.isMedia() {
			return field, true
		}
	}

	return Field{}, false
}

func (res Resource[M, U]) actionByKey(key string) (Action[M, U], bool) {
	for _, action := range res.Actions {
		if action.Key == key {
			return action, true
		}
	}

	return Action[M, U]{}, false
}

func (res Resource[M, U]) describeActions(ctx context.Context) ([]map[string]any, error) {
	descriptors := make([]map[string]any, 0, len(res.Actions))
	for _, action := range res.Actions {
		fields := make([]map[string]any, 0, len(action.Fields))
		for _, field := range action.Fields {
			descriptor, err := field.Descriptor(ctx)
			if err != nil {
				return nil, err
			}
			descriptor["visibility"] = map[string]bool{"index": false, "detail": false, "form": true}
			if field.isMedia() {
				descriptor["upload_url"] = panelPath(ctx) + "/uploads/" + res.Key + "/actions/" + action.Key + "/" + field.attribute
			}
			fields = append(fields, descriptor)
		}
		var confirm any
		if action.Confirm != "" {
			confirm = action.Confirm
		}
		descriptors = append(descriptors, map[string]any{
			"key":         action.Key,
			"label":       action.Label,
			"bulk":        action.Bulk,
			"destructive": action.Destructive,
			"confirm":     confirm,
			"fields":      fields,
		})
	}

	return descriptors, nil
}

func (res Resource[M, U]) runnableActions(ctx context.Context, record M, viewable bool) ([]string, error) {
	keys := []string{}
	if !viewable {
		return keys, nil
	}
	for _, action := range res.Actions {
		gated, err := actionGated(ctx, res.Key, action.Key)
		if err != nil {
			return nil, err
		}
		if !gated {
			continue
		}
		allowed, err := action.allows(ctx, record)
		if err != nil {
			return nil, err
		}
		if allowed {
			keys = append(keys, action.Key)
		}
	}

	return keys, nil
}

func (action Action[M, U]) allows(ctx context.Context, record M) (bool, error) {
	if action.Can == nil {
		return true, nil
	}

	return action.Can(ctx, auth.User[U](ctx), record)
}

func (res Resource[M, U]) runAction(ctx context.Context, key string, body map[string]any) (actionOutcome, bool, error) {
	action, found := res.actionByKey(key)
	if !found {
		return actionOutcome{}, false, nil
	}
	if err := authorizeAbility(ctx, res.Policy.ViewAny); err != nil {
		return actionOutcome{}, true, err
	}
	gated, err := actionGated(ctx, res.Key, action.Key)
	if err != nil {
		return actionOutcome{}, true, err
	}
	if !gated {
		return actionOutcome{}, true, auth.Deny("This action is unauthorized.")
	}
	ids, err := actionIDs(action.Label, action.Bulk, body["ids"])
	if err != nil {
		return actionOutcome{}, true, err
	}
	input, err := action.validate(ctx, body)
	if err != nil {
		return actionOutcome{}, true, err
	}

	var failures []actionFailure
	for _, id := range ids {
		reason, err := res.runAndRecord(ctx, action, id, input)
		var invalid *web.InputError
		if errors.As(err, &invalid) && len(ids) == 1 {
			return actionOutcome{}, true, err
		}
		if errors.As(err, &invalid) {
			reason = firstMessage(invalid.Fields)
			err = nil
		}
		if err != nil {
			return actionOutcome{}, true, err
		}
		if reason != "" {
			failures = append(failures, actionFailure{id: id, reason: reason})
		}
	}
	if len(failures) == 0 {
		res.clearStaged(ctx, input.media)
	}

	return actionOutcome{toast: actionSummary(action.Label, res.Name, len(ids), failures)}, true, nil
}

func (res Resource[M, U]) runAndRecord(ctx context.Context, action Action[M, U], id int64, input Input) (string, error) {
	ran := actionRanHook(ctx)
	if ran == nil && len(input.media) == 0 {
		return res.runOne(ctx, action, id, input)
	}

	return db.TransactionValue(ctx, func(ctx context.Context) (string, error) {
		reason, err := res.runOne(ctx, action, id, input)
		if err != nil || reason != "" || ran == nil {
			return reason, err
		}

		return "", ran(ctx, res.Key, action.Key, id)
	})
}

func (res Resource[M, U]) runOne(ctx context.Context, action Action[M, U], id int64, input Input) (string, error) {
	as := auth.User[U](ctx)
	record, err := res.find(ctx, as, id)
	var missing *db.NotFoundError
	if errors.As(err, &missing) {
		return "not found", nil
	}
	if err != nil {
		return "", err
	}
	viewable, err := res.allows(ctx, res.Policy.View, &record)
	if err != nil {
		return "", err
	}
	if !viewable {
		return "not found", nil
	}
	allowed, err := action.allows(ctx, record)
	if err != nil {
		return "", err
	}
	if !allowed {
		return "not allowed", nil
	}

	if err := action.Run(ctx, as, record, input); err != nil {
		return "", err
	}

	return "", res.appendActionMedia(ctx, action, record, input)
}

func (res Resource[M, U]) appendActionMedia(ctx context.Context, action Action[M, U], record M, input Input) error {
	for _, field := range action.Fields {
		references := input.media[field.attribute]
		if len(references) == 0 {
			continue
		}
		current, err := field.media.load(ctx, record)
		if err != nil {
			return err
		}
		kept := make([]any, 0, len(current)+len(references))
		for _, item := range current {
			kept = append(kept, mediaReference{id: item.ID})
		}
		if err := res.saveMedia(ctx, record, field, append(kept, references...)); err != nil {
			return err
		}
	}

	return nil
}

func actionIDs(label string, bulk bool, raw any) ([]int64, error) {
	var invalid validation.Errors
	ids, err := convert(raw, reflect.TypeFor[[]int64]())
	list, _ := ids.([]int64)
	switch {
	case err != nil || len(list) == 0:
		invalid.Add("ids", "Select at least one record.")
	case len(list) > maxActionRecords:
		invalid.Add("ids", fmt.Sprintf("Select at most %d records.", maxActionRecords))
	case len(list) > 1 && !bulk:
		invalid.Add("ids", label+" runs on one record at a time.")
	}
	if len(invalid) > 0 {
		return nil, &web.InputError{Fields: invalid}
	}

	return list, nil
}

func (action Action[M, U]) validate(ctx context.Context, body map[string]any) (Input, error) {
	declared := make(map[string]bool, len(action.Fields))
	for _, field := range action.Fields {
		declared[field.attribute] = true
	}

	var invalid validation.Errors
	for attribute := range body {
		if attribute != "ids" && !declared[attribute] {
			invalid.Add(attribute, fmt.Sprintf("%s has no field %q.", action.Label, attribute))
		}
	}

	values := make(map[string]any, len(action.Fields))
	media := map[string][]any{}
	for _, field := range action.Fields {
		value, present := body[field.attribute]
		if field.isMedia() {
			references, message := field.checkActionMedia(value, present)
			if message != "" {
				invalid.Add(field.attribute, message)
				continue
			}
			media[field.attribute] = references
			continue
		}
		if !present || value == nil || value == "" {
			if field.required {
				invalid.Add(field.attribute, field.requiredMessage())
			}
			continue
		}
		converted, message, err := checkValue(ctx, field, value, actionInputTypes[field.component])
		if err != nil {
			return Input{}, err
		}
		if message != "" {
			invalid.Add(field.attribute, message)
			continue
		}
		values[field.attribute] = converted
	}
	if len(invalid) > 0 {
		return Input{}, &web.InputError{Fields: invalid}
	}

	return Input{values: values, media: media}, nil
}

func (f Field) checkActionMedia(value any, present bool) ([]any, string) {
	if !present || value == nil {
		value = []any{}
	}
	references, message := f.checkMedia(value)
	if message != "" {
		return nil, message
	}
	for _, item := range references {
		if item.(mediaReference).token == "" {
			return nil, f.invalidMessage()
		}
	}
	if f.required && len(references) == 0 {
		return nil, f.requiredMessage()
	}

	return references, ""
}

func firstMessage(fields validation.Errors) string {
	for _, field := range fields {
		for _, message := range field.Messages {
			return strings.TrimSuffix(message, ".")
		}
	}

	return "invalid"
}

func actionSummary(label, singular string, total int, failures []actionFailure) string {
	if len(failures) == 0 && total == 1 {
		return label + ": done."
	}
	if len(failures) == 0 {
		return fmt.Sprintf("%s: %d done.", label, total)
	}

	summary := fmt.Sprintf("%s: %d of %d done.", label, total-len(failures), total)
	for index, failure := range failures {
		if index == shownFailures {
			return summary + fmt.Sprintf(" And %d more.", len(failures)-shownFailures)
		}
		summary += fmt.Sprintf(" %s #%d: %s.", singular, failure.id, failure.reason)
	}

	return summary
}
