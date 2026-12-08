use laravel::db::Builder;
use laravel::model::Model;
use serde_json::{Value, json};

use crate::field::{Field, View, qualified};

pub(crate) struct SortChoice {
    column: &'static str,
    descending: bool,
}

pub(crate) fn declared_sort<M: Model, U>(
    fields: &[Field<M, U>],
    attribute: Option<&str>,
    direction: Option<&str>,
) -> Option<SortChoice> {
    let descending = match direction? {
        "asc" => false,
        "desc" => true,
        _ => return None,
    };
    let attribute = attribute?;
    fields
        .iter()
        .find(|field| {
            field.attribute == attribute && field.shows_on(View::Index) && field.is_sortable()
        })
        .map(|field| SortChoice {
            column: field.attribute,
            descending,
        })
}

pub(crate) fn sort_prop(choice: Option<&SortChoice>) -> Value {
    match choice {
        Some(choice) => json!({
            "field": choice.column,
            "direction": if choice.descending { "desc" } else { "asc" },
        }),
        None => Value::Null,
    }
}

/// Orders by the chosen column ahead of the id tiebreak. A chosen sort replaces
/// any order the scope, `R::query()` or a lens already set; without one, theirs
/// stand.
pub(crate) fn sorted_by<M: Model>(query: Builder<M>, choice: Option<&SortChoice>) -> Builder<M> {
    let Some(choice) = choice else {
        return query;
    };
    let query = query.unordered();
    let column = qualified::<M>(choice.column);
    match choice.descending {
        true => query.order_by(column.desc()),
        false => query.order_by(column.asc()),
    }
}

#[cfg(test)]
mod tests {
    use laravel::model::model;
    use laravel::numeric::Decimal;
    use laravel::time::Timestamp;
    use laravel::time::civil::Date;
    use serde_json::{Value, json};

    use super::{declared_sort, sort_prop};
    use crate::field::{Field, SelectOption};
    use crate::media::MediaHooks;

    #[model]
    pub struct Car {
        pub id: u64,
        pub make: String,
        pub mileage: i64,
        pub rate: Decimal,
        pub due_on: Date,
        pub fuel_type: String,
        pub status: String,
        pub color: String,
        pub site: String,
        pub notes: String,
        pub vin: String,
        pub name: laravel::db::Json<Value>,
        pub updated_at: Timestamp,
    }

    type CarField = Field<Car, ()>;

    fn no_options(_: &()) -> crate::resource::BoxFuture<'_, laravel::Result<Vec<SelectOption>>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn checklist() -> CarField {
        Field::checklist(
            "Roles",
            "roles",
            |_| async { Ok(Vec::new()) },
            |_, _| async { Ok(Vec::new()) },
            |_, _, _| async { Ok(()) },
        )
    }

    fn tags() -> CarField {
        Field::tags(
            "Features",
            "features",
            |_| async { Ok(Vec::new()) },
            |_, _| async { Ok(Vec::new()) },
            |_, _, _| async { Ok(()) },
        )
    }

    fn images() -> CarField {
        Field::images(
            "Photos",
            "photos",
            MediaHooks::new(
                |_, _| async { Ok(Vec::new()) },
                |_, _, _| async { Ok(()) },
                |_, _, _, _| async { Err(laravel::Error::msg("no media")) },
            ),
        )
    }

    #[test]
    fn sortable_defaults_by_kind() {
        let cases: Vec<(&str, CarField, bool)> = vec![
            ("text", Field::text("Make", Car::make), true),
            ("number", Field::number("Mileage", Car::mileage), true),
            ("decimal", Field::decimal("Rate", Car::rate), true),
            ("date", Field::date("Due", Car::due_on), true),
            (
                "datetime",
                Field::datetime("Updated", Car::updated_at),
                true,
            ),
            (
                "select",
                Field::select("Fuel", Car::fuel_type, no_options),
                true,
            ),
            ("badge", Field::badge("Status", Car::status), true),
            ("color", Field::color("Color", Car::color), true),
            ("url", Field::url("Site", Car::site), true),
            ("markdown", Field::markdown("Notes", Car::notes), true),
            (
                "computed",
                Field::text("Label", Car::make).computed(|_| json!("")),
                false,
            ),
            (
                "computed with context",
                Field::text("Label", Car::make).computed_with(|_, _| async { Ok(json!("")) }),
                false,
            ),
            ("checklist", checklist(), false),
            ("tags", tags(), false),
            ("media", images(), false),
            (
                "turned off",
                Field::text("Make", Car::make).sortable(false),
                false,
            ),
            (
                "turned back on",
                Field::text("Make", Car::make)
                    .sortable(false)
                    .sortable(true),
                true,
            ),
            ("turned on without a column", tags().sortable(true), false),
        ];
        for (name, field, want) in cases {
            assert_eq!(field.is_sortable(), want, "{name}");
        }
    }

    #[cfg(feature = "spatie-translatable")]
    #[test]
    fn translatable_fields_do_not_sort() {
        let field: CarField = crate::translatable::text("Name", Car::name);

        assert!(!field.is_sortable());
        assert_eq!(
            sort_prop(declared_sort(&[field], Some("name"), Some("asc")).as_ref()),
            Value::Null
        );
    }

    #[test]
    fn declared_sort_reads_only_sortable_index_fields() {
        let fields: Vec<CarField> = vec![
            Field::text("Make", Car::make),
            Field::number("Mileage", Car::mileage),
            Field::text("VIN", Car::vin).hide_from_index(),
            Field::text("Notes", Car::notes).sortable(false),
            tags(),
        ];
        let cases = [
            (
                "ascending",
                Some("mileage"),
                Some("asc"),
                json!({ "field": "mileage", "direction": "asc" }),
            ),
            (
                "descending",
                Some("make"),
                Some("desc"),
                json!({ "field": "make", "direction": "desc" }),
            ),
            (
                "undeclared column",
                Some("password"),
                Some("asc"),
                Value::Null,
            ),
            (
                "the id column is not a field",
                Some("id"),
                Some("asc"),
                Value::Null,
            ),
            (
                "hidden from the index",
                Some("vin"),
                Some("asc"),
                Value::Null,
            ),
            ("turned off", Some("notes"), Some("asc"), Value::Null),
            ("no column", Some("features"), Some("asc"), Value::Null),
            ("missing direction", Some("mileage"), None, Value::Null),
            ("empty direction", Some("mileage"), Some(""), Value::Null),
            (
                "unknown direction",
                Some("mileage"),
                Some("up"),
                Value::Null,
            ),
            (
                "upper-case direction",
                Some("mileage"),
                Some("ASC"),
                Value::Null,
            ),
            (
                "injection through the field",
                Some("id;drop table cars"),
                Some("asc"),
                Value::Null,
            ),
            (
                "injection through the direction",
                Some("mileage"),
                Some("asc;--"),
                Value::Null,
            ),
            ("empty", None, None, Value::Null),
        ];
        for (name, attribute, direction, want) in cases {
            let got = sort_prop(declared_sort(&fields, attribute, direction).as_ref());
            assert_eq!(got, want, "{name}");
        }
    }
}
