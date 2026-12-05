package panel

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"net/http"
	"os"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	"go.laravel.com/auth"
	"go.laravel.com/db"
	"go.laravel.com/inertia"
	"go.laravel.com/validation"
	"go.laravel.com/web"
)

const (
	importMaxBytes    = 5 * 1024 * 1024
	importMaxRows     = 1000
	importMaxProblems = 20
)

var errImportRejected = errors.New("panel: import rejected")

type importColumn struct {
	index int
	id    bool
	field Field
}

type importRow struct {
	number int
	cells  []any
}

func (p *Panel) importSheet(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	ctx := r.Context()
	sheets := installedSpreadsheets(ctx)
	if !found || sheets == nil {
		return web.Abort(http.StatusNotFound)
	}
	allowed, err := definition.listed(ctx)
	if err != nil {
		return web.Fail(err)
	}
	if !allowed {
		return web.Abort(http.StatusForbidden)
	}
	input, err := r.Bind[struct {
		File *web.Upload `json:"file"`
	}]()
	if err != nil {
		return web.Fail(err)
	}
	format, content, problem := importedFile(input.File)
	if problem != "" {
		return importFailure(problem)
	}
	headers, rows, err := sheets.Read(ctx, format, content)
	if err != nil {
		return importFailure("The file could not be read.")
	}
	imported, problems, err := definition.importRows(ctx, headers, rows, format)
	if err != nil {
		return web.Fail(err)
	}
	if len(problems) > 0 {
		return importFailure(problems...)
	}
	inertia.Flash(r, "toast", importedMessage(definition, imported))

	return web.Redirect(p.options.Path + "/resources/" + definition.ResourceKey())
}

func importedFile(file *web.Upload) (string, []byte, string) {
	if file == nil {
		return "", nil, "The file field is required."
	}
	if file.Size > importMaxBytes {
		return "", nil, fmt.Sprintf("The file field must not be greater than %d kilobytes.", importMaxBytes/1024)
	}
	content, err := os.ReadFile(file.Path())
	if err != nil {
		return "", nil, "The file could not be read."
	}
	if bytes.HasPrefix(content, []byte("PK\x03\x04")) {
		return "xlsx", content, ""
	}
	if !utf8.Valid(content) {
		return "", nil, "The file field must be a file of type: csv, xlsx."
	}

	return "csv", content, ""
}

func importFailure(problems ...string) *web.Response {
	message := strings.Join(problems, "\n")

	return web.Fail(&web.InputError{Fields: validation.Errors{{Field: "import", Messages: []string{message}}}})
}

func importedMessage(definition ResourceDefinition, count int) string {
	name := definition.ResourceLabel()
	if count == 1 {
		name = definition.singularLabel()
	}

	return fmt.Sprintf("Imported %d %s.", count, strings.ToLower(name))
}

func (res Resource[M, U]) importColumns(headers []string) ([]importColumn, []string) {
	editable := map[string]Field{}
	known := map[string]bool{}
	for _, field := range res.Fields {
		known[field.attribute] = true
		if field.isColumn() && field.editable() {
			editable[field.attribute] = field
		}
	}
	seen := map[string]bool{}
	columns := []importColumn{}
	problems := []string{}
	for index, raw := range headers {
		header := strings.TrimSpace(raw)
		if header == "" {
			continue
		}
		if seen[header] {
			problems = append(problems, fmt.Sprintf("The file has a repeated column %q.", header))
			continue
		}
		seen[header] = true
		if header == "id" {
			columns = append(columns, importColumn{index: index, id: true})
			continue
		}
		if field, ok := editable[header]; ok {
			columns = append(columns, importColumn{index: index, field: field})
			continue
		}
		if !known[header] {
			problems = append(problems, fmt.Sprintf("The file has an unknown column %q.", header))
		}
	}

	return columns, problems
}

func (res Resource[M, U]) importRows(ctx context.Context, headers []string, rows [][]any, format string) (int, []string, error) {
	if err := res.Validate(); err != nil {
		return 0, nil, err
	}
	columns, problems := res.importColumns(headers)
	if len(problems) > 0 {
		return 0, problems, nil
	}
	filled := []importRow{}
	for index, cells := range rows {
		if !blankRow(cells) {
			filled = append(filled, importRow{number: index + 2, cells: cells})
		}
	}
	if len(filled) == 0 {
		return 0, []string{"The file has no rows."}, nil
	}
	if len(filled) > importMaxRows {
		return 0, []string{fmt.Sprintf("The file may not have more than %d rows.", importMaxRows)}, nil
	}

	imported := 0
	err := db.Transaction(ctx, func(ctx context.Context) error {
		for _, row := range filled {
			messages, err := res.importRow(ctx, columns, row.cells, format)
			if err != nil {
				return err
			}
			for _, message := range messages {
				problems = append(problems, fmt.Sprintf("Row %d: %s", row.number, message))
			}
			if len(messages) == 0 {
				imported++
			}
		}
		if len(problems) > 0 {
			return errImportRejected
		}

		return nil
	})
	if errors.Is(err, errImportRejected) {
		return 0, capped(problems), nil
	}
	if err != nil {
		return 0, nil, err
	}

	return imported, nil, nil
}

func (res Resource[M, U]) importRow(ctx context.Context, columns []importColumn, cells []any, format string) ([]string, error) {
	values := map[string]any{}
	var id *int64
	for _, column := range columns {
		cell := unescaped(cellAt(cells, column.index), format)
		if !column.id {
			values[column.field.attribute] = importValue(column.field, cell)
			continue
		}
		parsed, valid := importID(cell)
		if !valid {
			return []string{"The selected id is invalid."}, nil
		}
		id = parsed
	}

	as := auth.User[U](ctx)
	var err error
	if id == nil {
		_, err = res.Store(ctx, as, values)
	} else {
		err = res.Update(ctx, as, *id, values)
	}

	return rowMessages(err)
}

func rowMessages(err error) ([]string, error) {
	if err == nil {
		return nil, nil
	}
	var invalid *web.InputError
	if errors.As(err, &invalid) {
		messages := []string{}
		for _, field := range invalid.Fields {
			messages = append(messages, field.Messages...)
		}

		return messages, nil
	}
	switch web.StatusOf(err) {
	case http.StatusNotFound:
		return []string{"The selected id is invalid."}, nil
	case http.StatusForbidden:
		return []string{"This action is unauthorized."}, nil
	}

	return nil, err
}

func capped(problems []string) []string {
	if len(problems) <= importMaxProblems {
		return problems
	}
	shown := append([]string{}, problems[:importMaxProblems]...)

	return append(shown, fmt.Sprintf("…and %d more.", len(problems)-importMaxProblems))
}

func blankRow(cells []any) bool {
	for _, cell := range cells {
		if cell == nil {
			continue
		}
		if text, ok := cell.(string); ok && strings.TrimSpace(text) == "" {
			continue
		}

		return false
	}

	return true
}

func cellAt(cells []any, index int) any {
	if index >= len(cells) {
		return nil
	}

	return cells[index]
}

func unescaped(cell any, format string) any {
	text, ok := cell.(string)
	if !ok || format != "csv" || !strings.HasPrefix(text, "'") {
		return cell
	}

	return text[1:]
}

func importID(cell any) (*int64, bool) {
	if cell == nil || cell == "" {
		return nil, true
	}
	id, ok := wholeNumber(cell)
	if !ok || id < 1 {
		return nil, false
	}

	return &id, true
}

func importValue(field Field, cell any) any {
	if cell == nil || cell == "" {
		return nil
	}
	if field.translatable() {
		var translations map[string]any
		if err := json.Unmarshal([]byte(cellText(cell)), &translations); err == nil {
			return translations
		}

		return cellText(cell)
	}
	if field.component == "number" || field.component == "belongs_to" {
		if number, ok := wholeNumber(cell); ok {
			return number
		}
	}
	if moment, ok := cell.(time.Time); ok {
		if field.component == "date" {
			return moment.Format("2006-01-02")
		}

		return moment.UTC().Format(timestampLayout)
	}

	return cellText(cell)
}

func wholeNumber(cell any) (int64, bool) {
	switch typed := cell.(type) {
	case int64:
		return typed, true
	case float64:
		if math.IsInf(typed, 0) || math.IsNaN(typed) || typed != math.Trunc(typed) || math.Abs(typed) > 1<<53 {
			return 0, false
		}

		return int64(typed), true
	case string:
		trimmed := strings.TrimSpace(typed)
		if number, err := strconv.ParseInt(trimmed, 10, 64); err == nil {
			return number, true
		}
		number, err := strconv.ParseFloat(trimmed, 64)
		if err != nil {
			return 0, false
		}

		return wholeNumber(number)
	}

	return 0, false
}

func cellText(cell any) string {
	switch typed := cell.(type) {
	case string:
		return typed
	case int64:
		return strconv.FormatInt(typed, 10)
	case float64:
		return strconv.FormatFloat(typed, 'f', -1, 64)
	case bool:
		return strconv.FormatBool(typed)
	}

	return fmt.Sprint(cell)
}

func importURL(ctx context.Context, key string, canCreate bool) any {
	if installedSpreadsheets(ctx) == nil || !canCreate {
		return nil
	}

	return panelPath(ctx) + "/resources/" + key + "/import"
}
