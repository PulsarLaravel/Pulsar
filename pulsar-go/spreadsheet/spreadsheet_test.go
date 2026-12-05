package spreadsheet_test

import (
	"bytes"
	"context"
	"reflect"
	"strings"
	"testing"

	"panel.local/panel/spreadsheet"
)

var headers = []string{"id", "make", "mileage", "notes"}

var rows = [][]any{
	{int64(2), "Volvo", int64(12000), "'=1+1"},
	{int64(1), "Tesla", nil, ""},
}

func TestCSVRoundTrip(t *testing.T) {
	sheets := spreadsheet.New()
	var file bytes.Buffer

	if err := sheets.Write(context.Background(), "csv", &file, headers, rows); err != nil {
		t.Fatal(err)
	}
	read, cells, err := sheets.Read(context.Background(), "csv", file.Bytes())
	if err != nil {
		t.Fatal(err)
	}

	if !strings.Contains(file.String(), "2,Volvo,12000,'=1+1") {
		t.Fatalf("file = %q", file.String())
	}
	want := [][]any{{"2", "Volvo", "12000", "'=1+1"}, {"1", "Tesla", "", ""}}
	if !reflect.DeepEqual(read, headers) || !reflect.DeepEqual(cells, want) {
		t.Fatalf("read %v %#v", read, cells)
	}
}

func TestXLSXRoundTripKeepsNumbersTyped(t *testing.T) {
	sheets := spreadsheet.New()
	var file bytes.Buffer

	if err := sheets.Write(context.Background(), "xlsx", &file, headers, rows); err != nil {
		t.Fatal(err)
	}
	read, cells, err := sheets.Read(context.Background(), "xlsx", file.Bytes())
	if err != nil {
		t.Fatal(err)
	}

	if !bytes.HasPrefix(file.Bytes(), []byte("PK\x03\x04")) {
		t.Fatal("not an archive")
	}
	if !reflect.DeepEqual(read, headers) || len(cells) != 2 {
		t.Fatalf("read %v %#v", read, cells)
	}
	if cells[0][0] != float64(2) && cells[0][0] != int64(2) {
		t.Fatalf("id cell = %#v, want a number", cells[0][0])
	}
	if cells[0][3] != "'=1+1" || cells[0][1] != "Volvo" {
		t.Fatalf("row = %#v", cells[0])
	}
}

func TestUnreadableFilesFail(t *testing.T) {
	if _, _, err := spreadsheet.New().Read(context.Background(), "xlsx", []byte("PK\x03\x04 not really")); err == nil {
		t.Fatal("want an error")
	}
}
