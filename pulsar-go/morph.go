package panel

import (
	"context"
	"fmt"
	"reflect"
	"slices"
)

type MorphTypeMapping struct {
	value    string
	resource string
}

func MorphType(value, resourceKey string) MorphTypeMapping {
	return MorphTypeMapping{value: value, resource: resourceKey}
}

func MorphTo(label, name string, types ...MorphTypeMapping) Field {
	return Field{component: "morph_to", label: label, attribute: name, morphTypes: types, hideForm: true}
}

func MorphMany(label, attribute, resourceKey, name string) Field {
	return Field{
		component: "morph_many",
		label:     label,
		attribute: attribute,
		related:   resourceKey,
		morphName: name,
		hideIndex: true,
		hideForm:  true,
	}
}

func (f Field) morphTo() bool {
	return f.component == "morph_to"
}

func (f Field) morphMany() bool {
	return f.component == "morph_many"
}

func (f Field) morphMapping(value string) (MorphTypeMapping, bool) {
	for _, mapping := range f.morphTypes {
		if mapping.value == value {
			return mapping, true
		}
	}

	return MorphTypeMapping{}, false
}

func validateMorphTypes(definition ResourceDefinition, field Field, byKey map[string]ResourceDefinition) error {
	for _, mapping := range field.morphTypes {
		target, ok := byKey[mapping.resource]
		if !ok {
			return fmt.Errorf("panel: morph type %q on %q maps to unknown resource %q", mapping.value, definition.ResourceKey(), mapping.resource)
		}
		if target.userType() != definition.userType() {
			return fmt.Errorf("panel: morph type %q on %q maps to %q, whose user type differs", mapping.value, definition.ResourceKey(), mapping.resource)
		}
	}

	return nil
}

func (res Resource[M, U]) morphValue(name, parentKey string) (string, bool) {
	for _, field := range res.Fields {
		if !field.morphTo() || field.attribute != name {
			continue
		}
		for _, mapping := range field.morphTypes {
			if mapping.resource == parentKey {
				return mapping.value, true
			}
		}
	}

	return "", false
}

func (res Resource[M, U]) singularLabel() string {
	return res.Name
}

func (res Resource[M, U]) morphValues(ctx context.Context, field Field, records []M, resolved map[string]map[int64]any) error {
	columns := columnsOf[M]()
	byType := map[string][]int64{}
	for _, record := range records {
		reflected := reflect.ValueOf(record)
		value := reflected.FieldByIndex(columns[field.attribute+"_type"]).String()
		byType[value] = append(byType[value], reflected.FieldByIndex(columns[field.attribute+"_id"]).Int())
	}
	for value, ids := range byType {
		mapping, ok := field.morphMapping(value)
		if !ok {
			return fmt.Errorf("panel: a %s has morph type %q, which field %q doesn't declare", res.Name, value, field.attribute)
		}
		target, base, err := relatedResource(ctx, mapping.resource)
		if err != nil {
			return err
		}
		titles, viewable, err := target.related(ctx, ids)
		if err != nil {
			return err
		}
		values := make(map[int64]any, len(ids))
		for _, id := range ids {
			related := relatedValue(id, titles, viewable, fmt.Sprintf("%s/%d", base, id))
			related["type"] = value
			values[id] = related
		}
		resolved[field.attribute+":"+value] = values
	}

	return nil
}

func (res Resource[M, U]) morphValueOf(field Field, record reflect.Value, related map[string]map[int64]any) any {
	columns := columnsOf[M]()
	value := record.FieldByIndex(columns[field.attribute+"_type"]).String()
	id := record.FieldByIndex(columns[field.attribute+"_id"]).Int()

	return related[field.attribute+":"+value][id]
}

func morphTypeOptions(ctx context.Context, field Field) ([]map[string]any, error) {
	options := make([]map[string]any, 0, len(field.morphTypes))
	for _, mapping := range field.morphTypes {
		target, _, err := relatedResource(ctx, mapping.resource)
		if err != nil {
			return nil, err
		}
		options = append(options, map[string]any{"value": mapping.value, "resource": mapping.resource, "label": target.singularLabel()})
	}

	return options, nil
}

func missingMorphColumns(field Field, columns map[string][]int) []string {
	var missing []string
	for _, column := range []string{field.attribute + "_type", field.attribute + "_id"} {
		if _, ok := columns[column]; !ok {
			missing = append(missing, column)
		}
	}
	slices.Sort(missing)

	return missing
}
