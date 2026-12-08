package panel

import (
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"reflect"
	"strconv"
	"strings"

	"go.laravel.com/web"
)

type Spreadsheets struct {
	Write func(ctx context.Context, format string, sink io.Writer, headers []string, rows [][]any) error
	Read  func(ctx context.Context, format string, content []byte) ([]string, [][]any, error)
}

var spreadsheetTypes = map[string]string{
	"csv":  "text/csv; charset=utf-8",
	"xlsx": "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
}

const formulaStarts = "=+-@\t\r'"

type spreadsheetsKey struct{}

func installedSpreadsheets(ctx context.Context) *Spreadsheets {
	sheets, _ := ctx.Value(spreadsheetsKey{}).(*Spreadsheets)

	return sheets
}

func (p *Panel) export(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	sheets := installedSpreadsheets(r.Context())
	if !found || sheets == nil {
		return web.Abort(http.StatusNotFound)
	}
	format := r.PathValue("page")
	contentType, known := spreadsheetTypes[format]
	if !known {
		return web.Abort(http.StatusNotFound)
	}
	query := r.URL.Query()
	headers, rows, err := definition.exportRows(r.Context(), query.Get("search"), query, format)
	if err != nil {
		return web.Fail(err)
	}
	ctx := r.Context()

	return web.StreamDownload(definition.ResourceKey()+"."+format, func(sink io.Writer) error {
		return sheets.Write(ctx, format, sink, headers, rows)
	}).WithHeader("Content-Type", contentType)
}

func (res Resource[M, U]) exportFields() []Field {
	fields := []Field{}
	for _, field := range res.Fields {
		if field.isColumn() && field.visibleIn("detail") {
			fields = append(fields, field)
		}
	}

	return fields
}

func (res Resource[M, U]) exportRows(ctx context.Context, search string, params url.Values, format string) ([]string, [][]any, error) {
	if err := res.Validate(); err != nil {
		return nil, nil, err
	}
	if err := authorizeAbility(ctx, res.Policy.ViewAny); err != nil {
		return nil, nil, err
	}
	query, err := res.scoped(ctx)
	if err != nil {
		return nil, nil, err
	}
	query, _, err = res.filtered(ctx, query, params)
	if err != nil {
		return nil, nil, err
	}
	sort := declaredSort(res.Fields, params.Get("sort"), params.Get("direction"))
	records, err := sortedBy(res.searched(query, search), sort).OrderByDesc("id").Get(ctx)
	if err != nil {
		return nil, nil, err
	}

	fields := res.exportFields()
	headers := []string{"id"}
	for _, field := range fields {
		headers = append(headers, field.attribute)
	}
	columns := columnsOf[M]()
	rows := [][]any{}
	for _, record := range records {
		visible, err := res.allows(ctx, res.Policy.View, &record)
		if err != nil {
			return nil, nil, err
		}
		if !visible {
			continue
		}
		values := reflect.ValueOf(record)
		row := []any{exportCell(values.FieldByIndex(columns["id"]).Interface(), format)}
		for _, field := range fields {
			value := values.FieldByIndex(columns[field.attribute]).Interface()
			if field.translatable() {
				row = append(row, translationsCell(value))
				continue
			}
			row = append(row, exportCell(value, format))
		}
		rows = append(rows, row)
	}

	return headers, rows, nil
}

func translationsCell(value any) string {
	stored := map[string]any{}
	if encoded, err := json.Marshal(value); err == nil {
		json.Unmarshal(encoded, &stored)
	}
	encoded, _ := json.Marshal(stored)

	return string(encoded)
}

func exportCell(value any, format string) any {
	encoded := encodeValue(value)
	if encoded == nil {
		return nil
	}
	if text, ok := encoded.(string); ok {
		return defused(text, format)
	}
	reflected := reflect.ValueOf(encoded)
	switch reflected.Kind() {
	case reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64:
		return reflected.Int()
	case reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64:
		return int64(reflected.Uint())
	case reflect.Float32, reflect.Float64:
		return defused(strconv.FormatFloat(reflected.Float(), 'f', -1, 64), format)
	case reflect.Bool:
		return strconv.FormatBool(reflected.Bool())
	}

	return defused(fmt.Sprint(encoded), format)
}

func defused(text, format string) string {
	if format != "csv" || text == "" || !strings.ContainsRune(formulaStarts, rune(text[0])) {
		return text
	}

	return "'" + text
}

func exportURL(ctx context.Context, key string) any {
	if installedSpreadsheets(ctx) == nil {
		return nil
	}

	return panelPath(ctx) + "/resources/" + key + "/export"
}
