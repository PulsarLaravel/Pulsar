package panel

import (
	"go.laravel.com/model"
)

type sortChoice struct {
	column     string
	descending bool
}

func (f Field) sortable() bool {
	return f.isColumn() && !f.translatable() && !f.unsortable
}

func declaredSort(fields []Field, attribute, direction string) *sortChoice {
	if direction != "asc" && direction != "desc" {
		return nil
	}
	for _, field := range fields {
		if field.attribute == attribute && field.visibleIn("index") && field.sortable() {
			return &sortChoice{column: field.attribute, descending: direction == "desc"}
		}
	}

	return nil
}

func (choice *sortChoice) prop() any {
	if choice == nil {
		return nil
	}
	direction := "asc"
	if choice.descending {
		direction = "desc"
	}

	return map[string]any{"field": choice.column, "direction": direction}
}

// sortedBy orders by the chosen column ahead of the id tiebreak. A chosen sort
// replaces any order the Scope or a lens already set; without one, theirs stand.
func sortedBy[M any](query *model.Builder[M], choice *sortChoice) *model.Builder[M] {
	if choice == nil {
		return query
	}
	query = query.Reorder()
	if choice.descending {
		return query.OrderByDesc(choice.column)
	}

	return query.OrderBy(choice.column)
}
