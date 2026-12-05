package spreadsheet

import (
	"context"
	"fmt"
	"io"
	"os"

	simpleexcel "github.com/spatie/simple-excel-go"

	"panel.local/panel"
)

var formats = map[string]simpleexcel.Format{
	"csv":  simpleexcel.CSV,
	"xlsx": simpleexcel.XLSX,
}

func New() *panel.Spreadsheets {
	return &panel.Spreadsheets{Write: write, Read: read}
}

func write(_ context.Context, format string, sink io.Writer, headers []string, rows [][]any) error {
	kind, known := formats[format]
	if !known {
		return fmt.Errorf("spreadsheet: unknown format %q", format)
	}
	writer, err := simpleexcel.NewStreamWriter("export."+format, sink, simpleexcel.WriterOptions{Format: kind})
	if err != nil {
		return err
	}
	if err := writer.AddHeader(headers...); err != nil {
		return err
	}
	for _, row := range rows {
		if err := writer.AddRow(simpleexcel.Row{Values: row}); err != nil {
			return err
		}
	}

	return writer.Close()
}

func read(ctx context.Context, format string, content []byte) ([]string, [][]any, error) {
	kind, known := formats[format]
	if !known {
		return nil, nil, fmt.Errorf("spreadsheet: unknown format %q", format)
	}
	file, err := os.CreateTemp("", "panel-import-*."+format)
	if err != nil {
		return nil, nil, err
	}
	defer os.Remove(file.Name())
	if _, err := file.Write(content); err != nil {
		file.Close()

		return nil, nil, err
	}
	if err := file.Close(); err != nil {
		return nil, nil, err
	}
	reader, err := simpleexcel.NewReader(file.Name(), simpleexcel.ReaderOptions{Format: kind, PreserveEmptyRows: true})
	if err != nil {
		return nil, nil, err
	}

	var headers []string
	rows := [][]any{}
	first := true
	for row, err := range reader.NoHeaderRow().Rows(ctx) {
		if err != nil {
			return nil, nil, err
		}
		if first {
			first = false
			for _, value := range row.Values {
				headers = append(headers, fmt.Sprint(cell(value)))
			}
			continue
		}
		cells := make([]any, 0, len(row.Values))
		for _, value := range row.Values {
			cells = append(cells, cell(value))
		}
		rows = append(rows, cells)
	}

	return headers, rows, nil
}

func cell(value any) any {
	switch typed := value.(type) {
	case nil:
		return ""
	case int:
		return int64(typed)
	case int32:
		return int64(typed)
	case float32:
		return float64(typed)
	}

	return value
}
