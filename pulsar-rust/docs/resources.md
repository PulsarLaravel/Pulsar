# Resources

A resource is one admin screen for one model: its list, its detail page, and eventually its create and edit forms.
You describe a resource by implementing `panel::Resource`, and Pulsar builds every page from that description.

The worked example is the fleet demo's Cars resource, in `src/admin/cars.rs`.

## Declaring a resource

This outline shows the parts of a resource. The full version is in `src/admin/cars.rs` of the demo app.

```rust
impl Resource for CarsResource {
    type Model = Car;
    type User = User;

    const KEY: &'static str = "cars";
    const LABEL: &'static str = "Cars";
    const NAME: &'static str = "Car";

    fn fields() -> Vec<Field<Car, User>> {
        vec![
            Field::number("Year", Car::year).required().min(1990).max(2100),
            Field::text("VIN", Car::vin).required().max(17).unique().searchable().hide_from_index(),
            Field::belongs_to::<LocationsResource>("Location", Car::location_id).required(),
            Field::number("Mileage", Car::mileage).required().min(0).suffix("mi").grouped(),
            Field::text("Status", Car::status).hide_from_form(),
            Field::datetime("Updated", Car::updated_at),
        ]
    }

    fn query() -> Builder<Car> {
        Car::query()
    }

    fn record_id(car: &Car) -> u64 {
        car.id
    }

    async fn scope(user: &User, query: Builder<Car>) -> laravel::Result<Builder<Car>> {
        // narrow `query` to the records this user may see
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        // whether the list and navigation show this resource
    }

    // create, view, update and delete each take the user (and the car) and return Access
}
```

A resource's model needs an `id` column, which Pulsar reads, filters and orders by. Boot fails without one.

- `KEY`: The URL segment, so `KEY = "cars"` lives at `/admin/resources/cars`. Use lowercase letters, digits and dashes,
  starting with a letter.
- `LABEL`: The name in the navigation.
- `GROUP`: Optional, `Some("Fleet")`. Resources with the same group are listed together under that heading in the
  sidebar, which an admin can collapse. Without one, the resource is listed on its own under Resources.
- `ICON`: Optional, `Some("car")`. A [lucide](https://lucide.dev/icons) icon name for the sidebar, from this set: car,
  truck, users, user-round, building-2, map-pin, calendar, calendar-check, calendar-x, clipboard-list, file-text,
  folder, tag, box, package, store, shopping-cart, receipt, credit-card, briefcase, globe, mail, image, list, star,
  bell, settings, wrench, shield, key-round, history, activity, chart-bar, layout-dashboard. Other names, or none, show
  the label's first letter.
- `ADMIN`: Optional, `true`. Lists the resource in the sidebar's Admin section, below the app's resources, for the
  panel's own housekeeping. The roles, permissions and activity integrations set it.
- `LIVE`: Optional, `false`. Stops this resource's pages refreshing on changes. See [Live pages](live.md).
- `NAME`: The singular name used in error messages, such as `Car has no editable field "status".`
- `fields()`: The columns the panel shows and edits. Nothing else is readable or writable through the panel.
- `view_any`, `create`, `view`, `update`, `delete`: Who may see the list, add a record, and open, change or delete one.
- `scope`: Limits which records a user can reach at all.
- `order_by()`: Optional. The default order, see [Sorting](#sorting).
- `title`: Optional. Names a record wherever it's shown, such as the detail page's heading. It defaults to `"{NAME}
  #{id}"`, so `Car #3`.

Register resources on the provider in `src/app.rs`:

```rust
panel::PanelServiceProvider::new()
    .replacing_inertia::<HandleInertiaRequests>()
    .resource::<CarsResource>()
```

Pulsar checks each resource at boot. A key with uppercase letters or spaces, or two resources with the same key,
stop the app with an error that names the problem.

## Fields

Each field has a constructor that names its component, plus chainable settings such as `required()`, `max(n)`,
`unique()` and `searchable()`. [Fields](fields.md) lists every constructor and setting, and what each applies to.

## Relationships

`Field::belongs_to::<LocationsResource>("Location", Car::location_id)` links a car to the `LocationsResource`
registered on the provider. The panel then:

- shows the location's title, linked to its page, on the list and detail pages. Titles for a whole page load in one
  query.
- offers, on the form, only the locations that resource's `scope` lets the user reach, ordered by title.
- refuses, with `The selected location is invalid.`, any id outside that scope, even from a crafted request.

The related resource's `scope` and `view` policy decide everything, so you never repeat a tenant filter in a field.
If the user can reach the location but `view` refuses them, the title shows without a link. If the location is
outside their scope, only `#id` shows. The compiler checks that both resources share a user type.

`Field::has_many::<CarsResource>("Cars", Car::location_id)` on `LocationsResource` lists a location's cars on its
detail page, as a small index with its own search and pages of 10. It loads after the page renders. Its rows come
from `CarsResource::scope`, narrowed to the location, and its "Create" button opens the car form with the location
filled in and locked. The button is hidden when `CarsResource::create` refuses, and the whole list is hidden when
`CarsResource::view_any` refuses.

A `has_many` needs a matching `belongs_to` on the other side: here, `Field::belongs_to::<LocationsResource>` on
`Car::location_id`. The `back` column may be nullable, such as an `Option<u64>` `driver_id`. Without the matching
`belongs_to` the panel refuses to boot:

```text
panel: field "cars" on "locations" needs a BelongsTo on "cars"."location_id" pointing back at "locations"
```

A polymorphic relation stores the other record's type next to its id. An unavailability applies to a car or a
driver:

```rust
Field::morph_to("Applies to", Unavailability::unavailable_type, Unavailability::unavailable_id)
    .type_of::<CarsResource>("car")
    .type_of::<DriversResource>("driver")
```

`car` and `driver` are the names the model's `#[morph]` enum stores. Each record shows its car's or driver's title,
with the same scope and link rules as `belongs_to`. A stored type that isn't listed is a server error, since it
means the data is wrong. `morph_to` can't be edited yet, so it never appears on forms.

`CarsResource` then lists its unavailabilities with
`Field::morph_many::<UnavailabilitiesResource>("Unavailabilities", "unavailable")`. The panel refuses to boot when a
`type_of` resource isn't registered, or when the `morph_to` named `unavailable` doesn't list `CarsResource`:

```text
panel: morph type "car" on "unavailabilities" maps to unknown resource "cars"
panel: field "unavailabilities" on "cars" needs a MorphTo "unavailable" on "unavailabilities" that lists "cars"
```

### Breadcrumbs

Mark the `belongs_to` that links a record to where it lives with `.parent()`, and resource pages show a trail from
it:

```rust
Field::belongs_to::<LocationsResource>("Location", Vehicle::location_id).required().parent()
```

With a vehicle's parent set to its location, and the location's to its company, a vehicle's page reads
`Companies / Acme Holdings / Acme O'Hare Garage / 2026 Mercedes-Benz S-Class · FLT-0001`. Its edit page adds `Edit`.
A create page opened from a parent's card follows the parent's trail and ends with `New vehicle`.

Each ancestor loads through its resource's `scope` and `view` policy. The trail stops at the first one the user
can't view, or whose link is empty, so it never shows a title the user couldn't open. Each ancestor costs one
query. An error loading one fails the page rather than shortening the trail. A record whose title is empty shows as
its singular name and id, such as `Company #1`. It walks at most five
ancestors. `.parent()` on any other kind of field panics. A resource has at most one parent field, and parents can't
loop: the panel refuses to boot otherwise.

```text
panel: "cars" has two parent fields, "location_id" and "depot_id"
panel: the parent fields of "cars" loop back to it
```

### Collapsing and tabs

The Details card and every relation card can be collapsed, and the browser remembers it for each resource. To start a
relation card collapsed, call `.collapsed()`. A collapsed card doesn't load until it's opened, which keeps busy pages
fast:

```rust
panel::activity::field::<FleetActivity, Vehicle>().collapsed()
```

Cards that share a tab name show as one card with tabs, in field order. Only the open tab loads:

```rust
Field::has_many::<ReservationsResource>("Reservations", Reservation::vehicle_id).tab("Bookings"),
Field::morph_many::<UnavailabilitiesResource>("Unavailabilities", "unavailable").tab("Bookings"),
```

Each tab loads when it's opened, and the browser remembers the open tab. A tab group starts collapsed when its first
card is `.collapsed()`. `.collapsed()` and `.tab()` apply only to HasMany and MorphMany fields; on any other field the
app refuses to start.

## The list page

The list at `/admin/resources/{key}` shows 25 records per page, in the resource's default order (newest first unless
`order_by` declares another). The search box matches any searchable field as a substring, and `%` and `_` match
themselves. A bad page number (`0`, `-3`, `abc`) shows page 1, and a page past the end shows an empty list with that
page number.

Records the user's `view_any` or `scope` doesn't allow never appear, and the total counts only what the user can see.

With the spreadsheet integration, the list page also has Export and Import buttons. See
[Export and import](spreadsheets.md).

The detail page at `/admin/resources/{key}/{id}` shows the fields visible on detail. Its `can` flags come from the
same policies the server enforces. A record outside the scope returns `404`, the same as a missing one.

## Sorting

Every field backed by a column on the model is sortable by default. Clicking a heading on the list cycles ascending,
descending, then back to the default order, which is newest first (`id` descending) unless you declare another.
A tiebreak on `id` descending means paging through a sorted list never repeats or skips a row.

Has-many, morph-many, morph-to, checklist, tags, media, computed and translatable fields are never sortable. A
translatable field's column holds JSON. Turn sorting off for any other field with `.sortable(false)`:

```rust
Field::text("Title", User::title).max(120).sortable(false),
```

The URL carries `sort=<attribute>&direction=asc|desc`. A relation card on a detail page sorts on its own, with
`<relation>_sort=<field attribute>` and `<relation>_direction`. An unknown or unsortable field, a field hidden from
the index and a bad direction are all ignored, and the default order applies.

A `belongs_to` column sorts by the stored foreign-key id, not the related record's title, and a select or badge
sorts by the stored value, not the option label.

### Declaring a default order

Declare the default order by overriding `order_by` on the resource, using `Order::asc` and `Order::desc`. This example
is illustrative; the demo doesn't declare a resource-level order:

```rust
impl Resource for ReservationsResource {
    // ...
    fn order_by() -> Vec<Order<Reservation>> {
        vec![Order::desc(Reservation::starts_at)]
    }
}
```

A lens takes its own `.order_by(...)`, which replaces the resource's while that lens is open. A lens with none
follows the resource's. The demo's High mileage lens (`src/admin/vehicles.rs`) declares:

```rust
Lens::new("high-mileage", "High mileage", |_user, query| {
    query.filter(Vehicle::mileage.ge(20_000))
})
.order_by(vec![Order::desc(Vehicle::mileage)])
```

With nothing declared, the default is `id` descending (newest first). `id` descending also follows any declared
columns as a tiebreak, unless one of them is `id`. Every declared column must be a model column, or boot fails.

A relation card hides its foreign key, which holds the same value on every row, so it skips a default column that is
that foreign key and uses the next one, or `id` descending. A morph-many card also skips its morph type and id columns,
which are the same on every row.

**Scopes narrow, they don't order.** Declare order with `order_by`, never in `query()`, a `scope` or a lens query
closure. Any order they add is dropped, so the table can always report the order it really uses.

### What the table shows

The table always marks the column it is sorted by, whether the visitor chose that order or it is the default: the
heading shows an arrow and carries `aria-sort`. When the sorted column isn't shown, or is shown but not sortable, the
footer names the order: `Showing 1–25 of 2,674 · Newest first` for `id`, or `· Sorted by Mileage, descending` for any
other column. The same applies to a relation card and a lens.

### Clicking a heading

- On the default column while another column is sorted, a click returns to the default.
- On the default column while it shows, a click toggles between the opposite direction and the default, so every
  click visibly reorders the rows.
- On any other column, clicks cycle ascending, descending, then back to the default.
- Returning to the default removes `sort` and `direction` from the URL.

### Export, the list tool and search

Export, the AI and MCP list tool and global search follow the default order. Export also follows a chosen sort. The
list tool and global search take no sort, so they always use the default.

### Search and filters

Search and filters still apply to a sorted list. Search escapes `%`, `_` and `!`, so they match literally, and an
empty search adds no condition. A repeated URL param uses its first value.

## Global search

The search box at the top of the sidebar (press `/`) finds records across every resource. A resource takes part when
the admin passes its `view_any` and it has searchable fields; its `scope` applies and a record shows only if its `view`
policy allows. A search needs at least two characters. Each resource shows at most five results, in the resource's
default order (newest first unless `order_by` declares another). Set `const GLOBALLY_SEARCHABLE: bool = false;` to
leave a resource out.

## Filters

A filter narrows the list. It always runs after the resource's `scope`, so it can never show more than the user
could already see.

Call `.filterable()` on a field for a filter with no query code:

| Field | Filter |
| --- | --- |
| `Field::select` | a select of the field's options; `column = value` |
| `Field::badge` | a select of the `map` keys, sorted, labelled with a capital first letter |
| `Field::belongs_to` | a select of the related resource's records in scope, as on the form |
| `Field::date`, `Field::datetime` | a from–to date range; the `to` day is included whole |

`.filterable()` on any other field fails at boot with `panel: field "make" on "cars" can't be filtered`.

For anything one column can't express, return custom filters from `filters()`:

```rust
fn filters() -> Vec<Filter<Car, User>> {
    vec![Filter::date_range("available", "Available between", available_between)]
}
```

- `Filter::select(key, label, options, apply)` gets the chosen option's value as a `&str`.
- `Filter::select_from(key, label, options, apply)` is the same with options that don't depend on the user.
- `Filter::boolean(key, label, apply)` runs when the box is ticked.
- `Filter::date_range(key, label, apply)` gets `from` and `to` as `Option<Date>`.

`apply` receives the signed-in user and the scoped query and returns the narrowed query. It is synchronous; build
the conditions you need, such as `db::exists(...)` subqueries, rather than loading records. Keys use lowercase
letters, digits and underscores, and two filters on a resource can't share one. Field filters come first, in field
order, then custom filters.

Filters live in the URL: `filter_<key>=<value>`, `filter_<key>=1`, and `filter_<key>_from` / `filter_<key>_to` as
`YYYY-MM-DD`. A value outside a select's options (another company's location, say), a boolean other than `1`, a date
in another format and an unknown key are ignored. The page reports only the filters that applied.

## Lenses

A lens is a named view of a resource with its own query, such as "Licenses expiring in 60 days". It gets its own
page at `/admin/resources/{key}/lenses/{lens}`, and the list page links to it.

```rust
fn lenses() -> Vec<Lens<Driver, User>> {
    vec![Lens::new("licenses-expiring", "Licenses expiring in 60 days", licenses_expiring)]
}
```

- The query function receives the signed-in user and the scoped query, and returns the narrowed query. Ordering
  inside it is dropped; declare it with `.order_by(vec![Order::desc(Vehicle::mileage)])` instead. `id` descending
  comes after it, unless the order already names `id`.
- `.fields(vec![...])` is optional. Without it the lens shows the resource's index fields.
- The lens page has the list's search, filters and paging, and needs the same `view_any`. The `scope` runs first, so
  a lens can't show records the user couldn't already see.
- Keys follow the resource-key rules. A bad key, two lenses with one key and a lens `order_by` naming a missing
  column fail at boot. An unknown lens is a 404.

## Actions

An action is a named operation on records, such as "Check in" or "Cancel". Use one when a change has its own rules
or side effects, instead of letting admins edit the columns directly.

```rust
fn actions() -> Vec<Action<Reservation, User>> {
    vec![
        Action::new("check-in", "Check in", check_in)
            .fields(vec![Field::number_input("Odometer", "odometer").required().min(0)])
            .can(|_user, reservation| reservation.status == "active"),
        Action::new("cancel", "Cancel", cancel)
            .bulk()
            .destructive()
            .confirm("Cancel the selected reservations?")
            .can(|_user, reservation| reservation.status == "pending"),
    ]
}

async fn check_in(_user: User, reservation: Reservation, input: ActionInput) -> laravel::Result<()> {
    fleet::check_in(reservation.id, input.int("odometer")).await
}
```

- The run function is called once per record, with the signed-in user, the record and the validated input. Read the
  input with `input.int`, `input.text`, `input.date` or `input.value`. Return an `InvalidInput` to report a rule
  failure on a field. Any other error is a server error. Each run is the app's own: wrap it in `db::transaction` if
  it writes more than one row.
- `.can` is optional. It decides whether the action applies to a record, such as only pending reservations. Without
  it, anyone who can view the record may run the action.
- `.fields` makes the action open a form. Action fields aren't model columns, so build them with
  `Field::text_input`, `Field::number_input`, `Field::date_input` and `Field::select_input`, which take a name
  instead of a column and accept the same rules and messages as other fields. The name `ids` is taken. An action
  that isn't bulk may also ask for files with a media field; see [Files on actions](media.md#files-on-actions).
- `.confirm` asks before running. `.destructive()` styles the button as dangerous.
- `.bulk()` lets the action run on rows selected on the list and lens pages. Other actions run from the detail page,
  one record at a time.
- Every record goes through the `scope` and `view` before `.can` and the run. A record outside them is reported as
  not found and never runs, and the list's `view_any` is needed to run anything.
- After a run, the page shows a toast such as `Cancel: 2 of 3 done. Reservation #9: not allowed.` For a single
  record, field errors from the run show beside the form's fields instead.
- Keys follow the resource-key rules. A bad key, two actions with one key, and an action field of another kind all
  fail at boot.

## Creating, editing and deleting

The create form at `/admin/resources/{key}/new` posts JSON to `/admin/resources/{key}`. The edit form at
`/admin/resources/{key}/{id}/edit` sends `PUT` to the record. Both run the same validation as the Go package:

- A required field that is missing or empty gets `The {label} field is required.`
- Text longer than `max`, and numbers outside `min` or `max`, get the messages in the contract.
- A select value must be one of its options, which are scoped to the user, so a company admin can't pick another
  company's location. A bad choice gets `The selected {label} is invalid.`
- A unique field that another record already has gets `The {label} has already been taken.`
- A value of the wrong type gets `The {label} field must be a whole number.`
- A field that isn't on the form, such as `status`, is refused.

A failed save returns `422` with the first message per field. A successful save redirects to the record with a
`toast` flash. A relation card's "Create" button opens the form in a dialog and posts with
`?return=/admin/resources/locations/1`, so the save goes back to the parent page instead. `return` is used only
when it's a path inside the panel; anything else is ignored.

A create sends only the form's columns, so a `NOT NULL` column the form doesn't cover needs a value from the resource's
`defaults` hook, such as `values.set("opening_hours", "{}")`. Delete refuses with the policy's message as a `403`.

## Your own rules

`.rule` adds a check after the built-in ones. It receives the value as JSON and returns a message, or `None` to pass.
It runs on forms, imports, tools and action fields, only for a value that is present and not empty. Several rules run
in order; the first message wins.

```rust
Field::text("Timezone", Location::timezone).required().rule(|value| {
    let known = value.as_str().is_some_and(|name| laravel::time::tz::TimeZone::get(name).is_ok());
    (!known).then(|| "The timezone field must be a valid timezone.".to_owned())
}),
```

## Custom messages

Each field can replace the messages Pulsar shows for it, keyed by rule the way Laravel keys `vin.unique`. Rules you
don't name keep the contract's text:

- `required`: the value is missing or empty. Default: `The :attribute field is required.`
- `max`: text is too long, or a number is too big. Default: `The :attribute field must not be longer than :max
  characters.` / `… must not be greater than :max.`
- `min`: a number is too small. Default: `The :attribute field must be at least :min.`
- `selected`: a select value isn't one of its options. Default: `The selected :attribute is invalid.`
- `unique`: another record already has the value. Default: `The :attribute has already been taken.`
- `type`: the value has the wrong type. Default: `The :attribute field must be a :kind.`
- `color`: a color isn't `#rrggbb`. Default: `The :attribute field must be a hex color like #1e3a8a.`
- `url`: an address isn't an absolute `http` or `https` URL. Default: `The :attribute field must be a valid URL.`
- `places`: a decimal has too many digits after the point. Default: `The :attribute field may have at most :places
  decimal places.`

`:attribute` is the field's lowercased label. `:max`, `:min` and `:kind` are filled in where the rule uses them. For
example, the demo's license plate field:

```
Field::text("License plate", Car::license_plate)
    .required()
    .max(12)
    .unique()
    .searchable()
    .messages([
        ("required", "Every car needs a license plate."),
        ("unique", "That plate is already registered to another car."),
    ]),
```

The override applies to the create and edit forms, the list and detail pages stay the same.

## Reading and writing through code

`panel::read::<R>(user, id)` and `panel::update::<R>(user, id, values)` use the same fields, scope and policies as
the panel, so custom code can't do what the panel refuses. Undeclared attributes, and fields hidden from the form,
are rejected with a field error.
