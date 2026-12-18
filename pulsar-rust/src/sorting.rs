use std::fmt;
use std::marker::PhantomData;

use laravel::db::Builder;
use laravel::model::{Column, Model};
use serde_json::{Value, json};

use crate::field::{Field, View, qualified};

/// One column of a declared default order, made with [`Order::asc`] or
/// [`Order::desc`] from one of the model's columns.
///
/// A column must belong to the order's model:
///
/// ```compile_fail,E0308
/// use laravel::model::model;
/// use panel::Order;
///
/// #[model]
/// pub struct Vehicle { pub id: u64, pub mileage: i64 }
///
/// #[model]
/// pub struct Location { pub id: u64, pub name: String }
///
/// let orders: Vec<Order<Vehicle>> = vec![Order::asc(Location::name)];
/// ```
pub struct Order<M> {
    pub(crate) column: &'static str,
    pub(crate) descending: bool,
    model: PhantomData<fn() -> M>,
}

impl<M> Order<M> {
    pub fn asc<T>(column: Column<M, T>) -> Self {
        Self::on(column.name(), false)
    }

    pub fn desc<T>(column: Column<M, T>) -> Self {
        Self::on(column.name(), true)
    }

    pub(crate) const fn on(column: &'static str, descending: bool) -> Self {
        Self {
            column,
            descending,
            model: PhantomData,
        }
    }

    fn direction(&self) -> &'static str {
        if self.descending { "desc" } else { "asc" }
    }
}

impl<M> Clone for Order<M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M> Copy for Order<M> {}

impl<M> PartialEq for Order<M> {
    fn eq(&self, other: &Self) -> bool {
        self.column == other.column && self.descending == other.descending
    }
}

impl<M> fmt::Debug for Order<M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.column, self.direction())
    }
}

/// Checks that every column of a declared order is one of the model's.
pub(crate) fn missing_order_column<M: Model>(orders: &[Order<M>]) -> Option<&'static str> {
    orders
        .iter()
        .map(|order| order.column)
        .find(|column| !M::META.columns.iter().any(|known| known.name == *column))
}

/// The order a listing's rows follow: the sort the visitor chose, when the
/// request names a sortable index column, else the declared default.
pub(crate) struct ListSort<M> {
    chosen: Option<Order<M>>,
    defaults: Vec<Order<M>>,
}

/// Reads the chosen sort from the request against the shown fields. Defaults
/// are the lens's or resource's declared order; with none, newest first.
pub(crate) fn sort_of<M: Model, U>(
    fields: &[Field<M, U>],
    attribute: Option<&str>,
    direction: Option<&str>,
    defaults: Vec<Order<M>>,
) -> ListSort<M> {
    let defaults = match defaults.is_empty() {
        true => vec![newest_first()],
        false => defaults,
    };

    ListSort {
        chosen: declared_sort(fields, attribute, direction),
        defaults,
    }
}

/// The default order alone, for listings that take no sort.
pub(crate) fn default_sort<M: Model>(defaults: Vec<Order<M>>) -> ListSort<M> {
    sort_of::<M, ()>(&[], None, None, defaults)
}

fn declared_sort<M: Model, U>(
    fields: &[Field<M, U>],
    attribute: Option<&str>,
    direction: Option<&str>,
) -> Option<Order<M>> {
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
        .map(|field| Order::on(field.attribute, descending))
}

/// Rows are told apart by their `id` column, as Go's backend reads every
/// record's id, so the tiebreak and the "Newest first" label name `id`.
const ID: &str = "id";

const fn newest_first<M>() -> Order<M> {
    Order::on(ID, true)
}

fn is_id(column: &str) -> bool {
    column == ID
}

impl<M: Model> ListSort<M> {
    /// The columns the rows follow: the chosen column or the default, then
    /// `id` descending unless one of them already is `id`.
    pub(crate) fn orders(&self) -> Vec<Order<M>> {
        let mut orders = match self.chosen {
            Some(chosen) => vec![chosen],
            None => self.defaults.clone(),
        };
        if !orders.iter().any(|order| is_id(order.column)) {
            orders.push(newest_first());
        }

        orders
    }

    /// Describes the effective first order and the default's for the page.
    /// The label comes from the first field list declaring the column.
    pub(crate) fn prop<U>(&self, lists: &[&[Field<M, U>]]) -> Value {
        let effective = self.chosen.unwrap_or(self.defaults[0]);

        json!({
            "field": effective.column,
            "direction": effective.direction(),
            "label": sort_label(effective, lists),
            "default": self.chosen.is_none(),
            "default_field": self.defaults[0].column,
            "default_direction": self.defaults[0].direction(),
        })
    }
}

/// Orders the query. A scope never orders: any order it, `R::query()` or a
/// lens set is cleared first, so the reported sort is always the true one.
pub(crate) fn sorted<M: Model>(query: Builder<M>, sort: &ListSort<M>) -> Builder<M> {
    let mut query = query.unordered();
    for order in sort.orders() {
        let column = qualified::<M>(order.column);
        query = match order.descending {
            true => query.order_by(column.desc()),
            false => query.order_by(column.asc()),
        };
    }

    query
}

fn sort_label<M: Model, U>(order: Order<M>, lists: &[&[Field<M, U>]]) -> String {
    if is_id(order.column) {
        return match order.descending {
            true => "Newest first".to_owned(),
            false => "Oldest first".to_owned(),
        };
    }
    for fields in lists {
        if let Some(field) = fields
            .iter()
            .find(|field| field.attribute == order.column && !field.label.is_empty())
        {
            return field.label.to_owned();
        }
    }

    sentence_case(order.column)
}

/// `created_at` becomes `Created at`: underscores become spaces and only the
/// first character is upper-cased. Like Go's `unicode.ToUpper`, one character
/// maps to one: a character whose upper case is several, such as `ß`, stays.
fn sentence_case(column: &str) -> String {
    let words = column.replace('_', " ");
    let mut characters = words.chars();
    let Some(first) = characters.next() else {
        return String::new();
    };
    let mut upper = first.to_uppercase();
    let first = match (upper.next(), upper.next()) {
        (Some(single), None) => single,
        _ => first,
    };

    std::iter::once(first).chain(characters).collect()
}

#[cfg(test)]
mod tests {
    use laravel::model::model;
    use laravel::numeric::Decimal;
    use laravel::time::Timestamp;
    use laravel::time::civil::Date;
    use serde_json::{Value, json};

    use super::{Order, sentence_case, sort_of};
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
        let fields = [field];
        assert_eq!(
            sort_of(&fields, Some("name"), Some("asc"), Vec::new()).prop(&[&fields]),
            newest_first()
        );
    }

    fn newest_first() -> Value {
        json!({
            "field": "id", "direction": "desc", "label": "Newest first", "default": true,
            "default_field": "id", "default_direction": "desc",
        })
    }

    fn chosen(field: &str, direction: &str, label: &str) -> Value {
        json!({
            "field": field, "direction": direction, "label": label, "default": false,
            "default_field": "id", "default_direction": "desc",
        })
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
                chosen("mileage", "asc", "Mileage"),
            ),
            (
                "descending",
                Some("make"),
                Some("desc"),
                chosen("make", "desc", "Make"),
            ),
            (
                "undeclared column",
                Some("password"),
                Some("asc"),
                newest_first(),
            ),
            (
                "the id column is not a field",
                Some("id"),
                Some("asc"),
                newest_first(),
            ),
            (
                "hidden from the index",
                Some("vin"),
                Some("asc"),
                newest_first(),
            ),
            ("turned off", Some("notes"), Some("asc"), newest_first()),
            ("no column", Some("features"), Some("asc"), newest_first()),
            ("missing direction", Some("mileage"), None, newest_first()),
            ("empty direction", Some("mileage"), Some(""), newest_first()),
            (
                "unknown direction",
                Some("mileage"),
                Some("up"),
                newest_first(),
            ),
            (
                "upper-case direction",
                Some("mileage"),
                Some("ASC"),
                newest_first(),
            ),
            (
                "injection through the field",
                Some("id;drop table cars"),
                Some("asc"),
                newest_first(),
            ),
            (
                "injection through the direction",
                Some("mileage"),
                Some("asc;--"),
                newest_first(),
            ),
            ("empty", None, None, newest_first()),
        ];
        for (name, attribute, direction, want) in cases {
            let got = sort_of(&fields, attribute, direction, Vec::new()).prop(&[&fields]);
            assert_eq!(got, want, "{name}");
        }
    }

    fn label_fields() -> Vec<CarField> {
        vec![
            Field::number("Mileage", Car::mileage),
            Field::text("VIN", Car::vin).hide_from_index(),
        ]
    }

    #[test]
    fn the_default_order_and_its_tiebreak() {
        let fields = label_fields();
        let cases: Vec<(
            &str,
            Vec<Order<Car>>,
            Option<&str>,
            Option<&str>,
            Vec<Order<Car>>,
        )> = vec![
            (
                "nothing declared",
                vec![],
                None,
                None,
                vec![Order::desc(Car::id)],
            ),
            (
                "a declared column",
                vec![Order::asc(Car::vin)],
                None,
                None,
                vec![Order::asc(Car::vin), Order::desc(Car::id)],
            ),
            (
                "several declared columns",
                vec![Order::desc(Car::mileage), Order::asc(Car::vin)],
                None,
                None,
                vec![
                    Order::desc(Car::mileage),
                    Order::asc(Car::vin),
                    Order::desc(Car::id),
                ],
            ),
            (
                "oldest first",
                vec![Order::asc(Car::id)],
                None,
                None,
                vec![Order::asc(Car::id)],
            ),
            (
                "ending in id",
                vec![Order::desc(Car::mileage), Order::asc(Car::id)],
                None,
                None,
                vec![Order::desc(Car::mileage), Order::asc(Car::id)],
            ),
            (
                "id ahead of another column",
                vec![Order::asc(Car::id), Order::desc(Car::mileage)],
                None,
                None,
                vec![Order::asc(Car::id), Order::desc(Car::mileage)],
            ),
            (
                "a chosen sort replaces the default",
                vec![Order::asc(Car::vin)],
                Some("mileage"),
                Some("asc"),
                vec![Order::asc(Car::mileage), Order::desc(Car::id)],
            ),
            (
                "a chosen sort replaces oldest first",
                vec![Order::asc(Car::id)],
                Some("mileage"),
                Some("desc"),
                vec![Order::desc(Car::mileage), Order::desc(Car::id)],
            ),
        ];
        for (name, defaults, attribute, direction, want) in cases {
            assert_eq!(
                sort_of(&fields, attribute, direction, defaults).orders(),
                want,
                "{name}"
            );
        }
    }

    #[test]
    fn the_sort_label() {
        let fields = label_fields();
        let cases: Vec<(&str, Vec<Order<Car>>, Value)> = vec![
            ("newest first", vec![Order::desc(Car::id)], newest_first()),
            (
                "oldest first",
                vec![Order::asc(Car::id)],
                json!({ "field": "id", "direction": "asc", "label": "Oldest first", "default": true, "default_field": "id", "default_direction": "asc" }),
            ),
            (
                "a field hidden from the index",
                vec![Order::asc(Car::vin)],
                json!({ "field": "vin", "direction": "asc", "label": "VIN", "default": true, "default_field": "vin", "default_direction": "asc" }),
            ),
            (
                "a column with no field",
                vec![Order::desc(Car::updated_at)],
                json!({ "field": "updated_at", "direction": "desc", "label": "Updated at", "default": true, "default_field": "updated_at", "default_direction": "desc" }),
            ),
            (
                "only the first column",
                vec![Order::desc(Car::mileage), Order::asc(Car::vin)],
                json!({ "field": "mileage", "direction": "desc", "label": "Mileage", "default": true, "default_field": "mileage", "default_direction": "desc" }),
            ),
        ];
        for (name, defaults, want) in cases {
            assert_eq!(
                sort_of(&fields, None, None, defaults).prop(&[&fields]),
                want,
                "{name}"
            );
        }

        let unicode: Vec<CarField> = vec![Field::number("Kilométrage", Car::mileage)];
        let label =
            sort_of(&unicode, None, None, vec![Order::desc(Car::mileage)]).prop(&[&unicode]);
        assert_eq!(
            label["label"], "Kilométrage",
            "a Unicode label passes through unchanged"
        );
    }

    #[test]
    fn the_sort_label_prefers_the_first_field_list() {
        let lens_fields: Vec<CarField> = vec![Field::number("Odometer", Car::mileage)];
        let resource_fields = label_fields();
        let lists: [&[CarField]; 2] = [&lens_fields, &resource_fields];

        let own = sort_of(&lens_fields, None, None, vec![Order::desc(Car::mileage)]).prop(&lists);
        assert_eq!(own["label"], "Odometer", "want the lens's own label");
        let resource = sort_of(&lens_fields, None, None, vec![Order::asc(Car::vin)]).prop(&lists);
        assert_eq!(
            resource["label"], "VIN",
            "want the resource's label for a column the lens doesn't declare"
        );
    }

    /// A model keyed by another column, to show the order names `id` as Go's
    /// backend does, whatever the model's key.
    #[model]
    pub struct Plate {
        #[key]
        pub number: u64,
        pub id: u64,
        pub region: String,
    }

    #[test]
    fn the_fallback_and_tiebreak_name_id_whatever_the_key() {
        let fields: Vec<Field<Plate, ()>> = vec![Field::text("Region", Plate::region)];

        let fallback = sort_of(&fields, None, None, Vec::new());
        assert_eq!(fallback.orders(), vec![Order::desc(Plate::id)]);
        assert_eq!(fallback.prop(&[&fields])["field"], "id");
        assert_eq!(fallback.prop(&[&fields])["label"], "Newest first");

        let declared = sort_of(&fields, None, None, vec![Order::asc(Plate::region)]);
        assert_eq!(
            declared.orders(),
            vec![Order::asc(Plate::region), Order::desc(Plate::id)]
        );
        let by_key = sort_of(&fields, None, None, vec![Order::asc(Plate::number)]);
        assert_eq!(
            by_key.orders(),
            vec![Order::asc(Plate::number), Order::desc(Plate::id)]
        );
        assert_eq!(by_key.prop(&[&fields])["label"], "Number");
    }

    #[test]
    fn the_id_label_wins_over_a_field_for_id() {
        let mut fields: Vec<CarField> = vec![Field::number("Identifier", Car::mileage)];
        fields[0].attribute = "id";

        let got = sort_of(&fields, None, None, vec![Order::asc(Car::id)]).prop(&[&fields]);
        assert_eq!(got["label"], "Oldest first");
    }

    #[test]
    fn a_field_without_a_label_is_skipped() {
        let unlabelled: Vec<CarField> = vec![Field::text("", Car::vin)];
        let labelled = label_fields();

        let got = sort_of(&unlabelled, None, None, vec![Order::asc(Car::vin)])
            .prop(&[&unlabelled, &labelled]);
        assert_eq!(got["label"], "VIN");
        let alone =
            sort_of(&unlabelled, None, None, vec![Order::asc(Car::vin)]).prop(&[&unlabelled]);
        assert_eq!(alone["label"], "Vin");
    }

    #[test]
    fn sentence_case_upper_cases_only_the_first_character() {
        for (column, want) in [
            ("created_at", "Created at"),
            ("vin", "Vin"),
            ("license_plate_number", "License plate number"),
            ("_hidden", " hidden"),
            ("été_prévu", "Été prévu"),
            ("ß_zone", "ß zone"),
            ("", ""),
        ] {
            assert_eq!(sentence_case(column), want, "{column:?}");
        }
    }
}
