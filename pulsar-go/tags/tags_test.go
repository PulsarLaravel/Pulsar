package tags_test

import (
	"testing"

	"panel.local/panel"
	"panel.local/panel/tags"
)

type car struct {
	ID   int64  `json:"id"`
	Make string `json:"make"`
}

type person struct {
	ID int64 `json:"id"`
}

func TestFieldIsATagsFieldWithNoColumn(t *testing.T) {
	cars := panel.Resource[car, person]{
		Key:    "cars",
		Name:   "Car",
		Fields: []panel.Field{panel.Text("Make", "make"), tags.Field[car]("Features", "features", "features")},
	}
	if err := cars.Validate(); err != nil {
		t.Fatalf("Validate() = %v", err)
	}
	if columns := cars.ColumnLabels(); len(columns) != 1 {
		t.Fatalf("column labels = %v, want only make", columns)
	}
}
