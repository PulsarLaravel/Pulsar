# Resources

A resource is one admin screen for one model: its list, its detail page, and eventually its create and edit forms.
You describe a resource with a value of `panel.Resource`, and Pulsar builds every page from that description.
Nothing in the panel knows about your models in advance.

The worked example is the fleet demo's Cars resource, in `admin/cars.go`.

## Declaring a resource

```go
var Cars = panel.Resource[models.Car, models.User]{
	Key:   "cars",
	Label: "Cars",
	Name:  "Car",
	Fields: []panel.Field{
		panel.Number("Year", "year").Required().Min(1990).Max(2100),
		panel.Text("VIN", "vin").Required().Max(17).Unique().Searchable(),
		panel.BelongsTo("Location", "location_id", "locations").Required(),
		panel.Number("Mileage", "mileage").Required().Min(0).Suffix("mi").Grouped(),
		panel.Text("Status", "status").HideFromForm(),
		panel.DateTime("Updated", "updated_at"),
	},
	Policy: panel.Policy[models.Car, models.User]{
		ViewAny: policies.ViewAnyCar(),
		Create:  policies.CreateCar(),
		View:    policies.ViewCar,
		Update:  policies.UpdateCar,
		Delete:  policies.DeleteCar,
	},
	Scope: carScope,
}
```

A resource's model needs an `id` column, which Pulsar reads, filters and orders by. Boot fails without one.

- `Key`: The URL segment, so `Key: "cars"` lives at `/admin/resources/cars`. Use lowercase letters, digits and dashes,
  starting with a letter.
- `Label`: The name in the navigation.
- `Group`: Optional. Resources with the same group are listed together under that heading in the sidebar, which an admin
  can collapse. Without one, the resource is listed on its own under Resources.
- `Icon`: Optional. A [lucide](https://lucide.dev/icons) icon name for the sidebar, from this set: car, truck, users,
  user-round, building-2, map-pin, calendar, calendar-check, calendar-x, clipboard-list, file-text, folder, tag, box,
  package, store, shopping-cart, receipt, credit-card, briefcase, globe, mail, image, list, star, bell, settings,
  wrench, shield, key-round, history, activity, chart-bar, layout-dashboard. Other names, or none, show the label's
  first letter.
- `Admin`: Optional. `true` lists the resource in the sidebar's Admin section, below the app's resources, for the
  panel's own housekeeping. The roles, permissions and activity integrations set it.
- `Name`: The singular name used in error messages, such as `Car has no editable field "status".`
- `Fields`: The columns the panel shows and edits. Nothing else is readable or writable through the panel.
- `Policy`: Who may see the list, open a record, create, change, or delete one.
- `Scope`: Limits which records a user can reach at all.
- `OrderBy`: Optional. The default order, see [Sorting](#sorting).
- `Title`: Optional. `func(M) string` naming a record wherever it's shown, such as the detail page's heading. It
  defaults to `"{Name} #{id}"`, so `Car #3`.

Register resources in `configurePanel` in `bootstrap/app.go`:

```go
options.Resources = []panel.ResourceDefinition{admin.Cars}
```

Pulsar checks each resource when the app starts. A misspelled column, a `Select` without options, a key with
uppercase letters or spaces, or two resources with the same key stop the app with an error that names the problem.

## Fields

Each field has a constructor that names its component, plus chainable settings such as `Required()`, `Max(n)`,
`Unique()` and `Searchable()`. [Fields](fields.md) lists every constructor and setting, and what each applies to.

## Relationships

`panel.BelongsTo("Location", "location_id", "locations")` links a car to the resource registered under the key
`locations`. The panel then:

- shows the location's title, linked to its page, on the list and detail pages. Titles for a whole page load in one
  query.
- offers, on the form, only the locations that resource's `Scope` lets the user reach, ordered by title.
- refuses, with `The selected location is invalid.`, any id outside that scope, even from a crafted request.

The related resource's `Scope` and `View` policy decide everything, so you never repeat a tenant filter in a field.
If the user can reach the location but its `View` policy refuses them, the title shows without a link. If the
location is outside their scope, only `#id` shows.

`panel.HasMany("Cars", "cars", "cars", "location_id")` on Locations lists a location's cars on its detail page, as
a small index with its own search and pages of 10. It loads after the page renders. Its rows come from the Cars
resource's `Scope`, narrowed to the location, and its "Create" button opens the car form with the location filled
in and locked. The button is hidden when the Cars `Create` policy refuses, and the whole list is hidden when Cars'
`ViewAny` refuses.

A HasMany needs a matching `BelongsTo` on the other side: here, a `BelongsTo` on the car's `location_id` pointing
at `locations`.

A polymorphic relation stores the other record's type next to its id. An unavailability applies to a car or a
driver:

```go
panel.MorphTo("Applies to", "unavailable", panel.MorphType("car", "cars"), panel.MorphType("driver", "drivers"))
```

`car` and `driver` are the values stored in `unavailable_type`. Each record shows its car's or driver's title, with
the same scope and link rules as `BelongsTo`. A stored type that isn't listed is a server error, since it means the
data is wrong. MorphTo can't be edited yet, so it never appears on forms.

Cars then list their unavailabilities with
`panel.MorphMany("Unavailabilities", "unavailabilities", "unavailabilities", "unavailable")`. The MorphTo named
`unavailable` must list `cars`.

Resources refer to each other by key, which Go needs because two package-level resources can't point at each other
directly. The app refuses to start when a key names no registered resource, when the user types differ, or when a
HasMany has no matching BelongsTo:

```text
panel: field "cars" on "locations" needs a BelongsTo on "cars"."location_id" pointing back at "locations"
panel: morph type "car" on "unavailabilities" maps to unknown resource "carz"
panel: field "unavailabilities" on "cars" needs a MorphTo "unavailable" on "unavailabilities" that lists "cars"
```

## Policies

Every resource needs a policy. An ability is a function that returns `nil` to allow an action, or an error to refuse
it. Use `auth.Deny` for a message, and `auth.DenyAsNotFound` to hide that the record exists.

- `ViewAny` decides whether the resource appears in navigation and whether its list opens.
- `Create` decides whether the create form opens and saves.
- `View`, `Update` and `Delete` take the record, so they can compare its data with the user's.

For example, the Cars delete rule refuses a car that has reservations:

```go
return auth.Deny("This car has reservations and can't be deleted.")
```

Policies run on the server for every request, including requests that don't come from the panel's own pages.

## Scope

`Scope` narrows every query for a resource. Use it for tenant limits, so a company admin only sees their own
company's records:

```go
func carScope(ctx context.Context, as *models.User, query *model.Builder[models.Car]) (*model.Builder[models.Car], error) {
	if as.CompanyID == nil {
		return query, nil
	}

	locations, err := companyLocations(ctx, *as.CompanyID)
	if err != nil {
		return nil, err
	}
	ids := make([]int64, 0, len(locations))
	for _, location := range locations {
		ids = append(ids, location.ID)
	}

	return query.WhereIn("location_id", ids), nil
}
```

A record outside the scope returns `404`, the same as a record that doesn't exist, so the panel doesn't reveal that
it's there.

## The list page

The list at `/admin/resources/{key}` shows 25 records per page, in the resource's default order (newest first unless
`OrderBy` declares another). The search box matches any searchable field, case-insensitively, as a substring. `%`
and `_` in the search match themselves, not wildcards.

A bad page number (`0`, `-3`, `abc`) shows page 1. A page past the end shows an empty list with the real page
number, not an error. Records the user's `ViewAny` or `Scope` doesn't allow never appear, and the total counts only
what the user can see.

With the spreadsheet integration, the list page also has Export and Import buttons. See
[Export and import](spreadsheets.md).

The detail page at `/admin/resources/{key}/{id}` shows the fields visible on detail. Its `can` flags tell the page which
actions to offer, and they are computed from the same policies the server enforces.

## Sorting

Every field backed by a column on the model is sortable by default. Clicking a heading on the list cycles ascending,
descending, then back to the default order, which is newest first (`id` descending) unless you declare another.
A tiebreak on `id` descending means paging through a sorted list never repeats or skips a row.

Has-many, morph-many, morph-to, checklist, tags, media, computed and translatable fields are never sortable. A
translatable field's column holds JSON. Turn sorting off for any other field with `.Sortable(false)`:

```go
panel.Text("Title", "title").Max(120).Sortable(false),
```

The URL carries `sort=<attribute>&direction=asc|desc`. A relation card on a detail page sorts on its own, with
`<relation>_sort=<field attribute>` and `<relation>_direction`. An unknown or unsortable field, a field hidden from
the index and a bad direction are all ignored, and the default order applies.

A `belongs_to` column sorts by the stored foreign-key id, not the related record's title, and a select or badge
sorts by the stored value, not the option label.

### Declaring a default order

Declare the default order with `OrderBy` on the resource, using `panel.Asc` and `panel.Desc`. This example is
illustrative; the demo doesn't declare a resource-level order:

```go
var Reservations = panel.Resource[models.Reservation, models.User]{
    Key:     "reservations",
    OrderBy: []panel.Order{panel.Desc("starts_at")},
    // ...
}
```

A lens takes its own `OrderBy`, which replaces the resource's while that lens is open. A lens with none follows the
resource's. The demo's High mileage lens (`pulsar-go-demo/admin/vehicles.go`) declares:

```go
{
    Key:     "high-mileage",
    Label:   "High mileage",
    Query:   highMileage,
    OrderBy: []panel.Order{panel.Desc("mileage")},
},
```

With nothing declared, the default is `id` descending (newest first). `id` descending also follows any declared
columns as a tiebreak, unless one of them is `id`. Every declared column must be a model column, or boot fails.

A relation card hides its foreign key, which holds the same value on every row, so it skips a default column that is
that foreign key and uses the next one, or `id` descending. A morph-many card also skips its morph type and id columns,
which are the same on every row.

**Scopes narrow, they don't order.** Declare order with `OrderBy`, never in a `Scope` or a lens `Query`. Any order a
scope or lens query adds is dropped, so the table can always report the order it really uses.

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
the admin passes its `ViewAny` and it has searchable fields; its `Scope` applies and a record shows only if its `View`
policy allows. A search needs at least two characters. Each resource shows at most five results, in the resource's
default order (newest first unless `OrderBy` declares another). Set `HideFromGlobalSearch: true` to leave a resource
out.

## Filters

A filter narrows the list. It always runs after the resource's `Scope`, so it can never show more than the user
could already see.

Mark a field `.Filterable()` for a filter with no query code:

| Field | Filter |
| --- | --- |
| `Select` | a select of the field's options; `column = value` |
| `Badge` | a select of the `Map` keys, sorted, labelled with a capital first letter |
| `BelongsTo` | a select of the related resource's records in scope, as on the form |
| `Date`, `DateTime` | a from–to date range; the `to` day is included whole |

`.Filterable()` on any other field fails at boot with `panel: field "make" on "cars" can't be filtered`.

For anything one column can't express, add a custom filter to `Filters`:

```go
Filters: []panel.Filter[models.Car, models.User]{
    panel.DateRangeFilter("available", "Available between", availableBetween),
},
```

- `panel.SelectFilter(key, label, options, apply)` gets the chosen option's value as a string.
- `panel.BooleanFilter(key, label, apply)` runs when the box is ticked.
- `panel.DateRangeFilter(key, label, apply)` gets `from` and `to` as `*date.Date`; either may be `nil`.

`apply` receives the context, the signed-in user and a query to narrow, and returns it. Its conditions are wrapped
in parentheses and joined to the scope with AND, so an `OrWhere` inside it can't reach past the scope. Keys use
lowercase letters, digits and underscores, and two filters on a resource can't share one. Field filters come first,
in field order, then custom filters.

Filters live in the URL: `filter_<key>=<value>`, `filter_<key>=1`, and `filter_<key>_from` / `filter_<key>_to` as
`YYYY-MM-DD`. A value outside a select's options (another company's location, say), a boolean other than `1`, a date
in another format and an unknown key are ignored. The page reports only the filters that applied.

## Lenses

A lens is a named view of a resource with its own query, such as "Licenses expiring in 60 days". It gets its own
page at `/admin/resources/{key}/lenses/{lens}`, and the list page links to it.

```go
Lenses: []panel.Lens[models.Driver, models.User]{
    {
        Key:     "licenses-expiring",
        Label:   "Licenses expiring in 60 days",
        Query:   licensesExpiring,
        OrderBy: []panel.Order{panel.Asc("license_expiry")},
    },
},
```

- `Query` receives the context, the signed-in user and a query to narrow, and returns it. Its conditions are wrapped
  in parentheses and joined to the scope with AND, so an `OrWhere` inside it can't reach past the scope. Ordering set
  inside `Query` is dropped; put it in `OrderBy` instead, such as `[]panel.Order{panel.Desc("mileage")}`. `id`
  descending comes after it, unless the order already names `id`.
- `Fields` is optional. Without it the lens shows the resource's index fields.
- The lens page has the list's search, filters and paging, and needs the same `ViewAny`. The `Scope` runs first, so a
  lens can't show records the user couldn't already see.
- Keys follow the resource-key rules. A bad key, two lenses with one key, a lens without a `Query`, and a lens field
  or `OrderBy` naming a missing column all fail at boot. An unknown lens is a 404.

## Actions

An action is a named operation on records, such as "Check in" or "Cancel". Use one when a change has its own rules
or side effects, instead of letting admins edit the columns directly.

```go
Actions: []panel.Action[models.Reservation, models.User]{
    {
        Key:    "check-in",
        Label:  "Check in",
        Fields: []panel.Field{panel.Number("Odometer", "odometer").Required().Min(0)},
        Can:    inStatus("active"),
        Run:    checkIn,
    },
    {
        Key:         "cancel",
        Label:       "Cancel",
        Bulk:        true,
        Destructive: true,
        Confirm:     "Cancel the selected reservations?",
        Can:         inStatus("pending"),
        Run:         cancel,
    },
},

func checkIn(ctx context.Context, as *models.User, reservation models.Reservation, input panel.Input) error {
    return fleet.CheckIn(ctx, reservation.ID, input.Int("odometer"))
}
```

- `Run` is called once per record, with the validated input. Read it with `input.Int`, `input.Text`, `input.Date` or
  `input.Value`. Return a `*web.InputError` to report a rule failure on a field. Any other error
  is a server error. Each run is the app's own: wrap it in a transaction if it writes more than one row.
- `Can` is optional. It decides whether the action applies to a record, such as only pending reservations. Without
  it, anyone who can view the record may run the action.
- `Fields` makes the action open a form. Action fields use `Text`, `Number`, `Select` and `Date`, with the
  same rules and messages as the resource form. Their names are free, except `ids`. An action that isn't bulk may
  also ask for files with a media field; see [Files on actions](media.md#files-on-actions).
- `Confirm` asks before running. `Destructive` styles the button as dangerous.
- `Bulk` lets the action run on rows selected on the list and lens pages. Other actions run from the detail page,
  one record at a time.
- Every record goes through the `Scope` and the `View` policy before `Can` and `Run`. A record outside them is
  reported as not found and never runs, and the list's `ViewAny` is needed to run anything.
- After a run, the page shows a toast such as `Cancel: 2 of 3 done. Reservation #9: not allowed.` For a single
  record, field errors from `Run` show beside the form's fields instead.
- Keys follow the resource-key rules. A bad key, two actions with one key, an action without `Run`, and an action
  field of another kind all fail at boot.

## Breadcrumbs

Mark the BelongsTo that links a record to where it lives with `Parent()`, and resource pages show a trail from it:

```go
panel.BelongsTo("Location", "location_id", "locations").Required().Parent()
```

With a vehicle's parent set to its location, and the location's to its company, a vehicle's page reads
`Companies / Acme Holdings / Acme O'Hare Garage / 2026 Mercedes-Benz S-Class · FLT-0001`. Its edit page adds `Edit`.
A create page opened from a parent's card follows the parent's trail and ends with `New vehicle`.

Each ancestor loads through its resource's `Scope` and `View` policy. The trail stops at the first one the user
can't view, or whose link is empty, so it never shows a title the user couldn't open. Each ancestor costs one
query. An error loading one fails the page rather than shortening the trail. A record whose title is empty shows as
its singular name and id, such as `Company #1`. It walks at most five
ancestors. A resource has at most one parent field, and parents can't loop: the app refuses to start otherwise.

```text
panel: "cars" has two parent fields, "location_id" and "depot_id"
panel: the parent fields of "cars" loop back to it
```

## Collapsing and tabs

The Details card and every relation card can be collapsed, and the browser remembers it for each resource. To start a
relation card collapsed, call `Collapsed()`. A collapsed card doesn't load until it's opened, which keeps busy pages
fast:

```go
activity.Field().Collapsed()
```

Cards that share a tab name show as one card with tabs, in field order. Only the open tab loads:

```go
panel.HasMany("Reservations", "reservations", "reservations", "vehicle_id").Tab("Bookings"),
panel.MorphMany("Unavailabilities", "unavailabilities", "unavailabilities", "unavailable").Tab("Bookings"),
```

Each tab loads when it's opened, and the browser remembers the open tab. A tab group starts collapsed when its first
card is `Collapsed()`. `Collapsed()` and `Tab()` apply only to HasMany and MorphMany fields; on any other field the app
refuses to start.

## Creating, editing and deleting

The create form at `/admin/resources/{key}/new` posts JSON to `/admin/resources/{key}`. The edit form at
`/admin/resources/{key}/{id}/edit` sends `PUT` to the record. Both use the same validation:

- A required field that is missing or empty gets `The {label} field is required.`
- Text longer than `Max`, and numbers outside `Min` or `Max`, get the messages in the contract.
- A select value must be one of its options, which are scoped to the user, so a company admin can't pick another
  company's location. A bad choice gets `The selected {label} is invalid.`
- A unique field that another record already has gets `The {label} has already been taken.`
- A value of the wrong type, such as `lots` for mileage, gets `The {label} field must be a whole number.`
- A field that isn't on the form, such as `status`, is refused.

A failed save returns `422` with the first message per field. A successful save redirects to the record with a
`toast` flash. A relation card's "Create" button opens the form in a dialog and posts with
`?return=/admin/resources/locations/1`, so the save goes back to the parent page instead. `return` is used only
when it's a path inside the panel; anything else is ignored.

A create sends only the form's columns, so a `NOT NULL` column the form doesn't cover needs a value from the
resource's `Defaults` hook, which returns a map of column to value, such as `{"opening_hours": "{}"}`. Delete refuses
with the policy's message, such as `This car has reservations and can't be deleted.`, as a `403`.

## Your own rules

`Rule` adds a check after the built-in ones. It receives the converted value and returns a message, or `""` to pass.
It runs on forms, imports, tools and action fields, only for a value that is present and not empty. Several rules run
in order; the first message wins.

```go
panel.Text("Timezone", "timezone").Required().Rule(func(value any) string {
	name, _ := value.(string)
	if _, err := time.LoadLocation(name); err != nil {
		return "The timezone field must be a valid timezone."
	}
	return ""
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
panel.Text("License plate", "license_plate").Required().Max(12).Unique().Searchable().Messages(map[string]string{
	"required": "Every car needs a license plate.",
	"unique":   "That plate is already registered to another car.",
}),
```

The override applies to the create and edit forms, the list and detail pages stay the same.

## Reading and writing through code

`Read`, `Store`, `Update` and `Delete` are available for code outside the panel. They use the same fields, policies and
scope as the panel, so custom code can't do what the panel refuses:

```go
values, err := admin.Cars.Read(ctx, &user, carID)
err = admin.Cars.Update(ctx, &user, carID, map[string]any{"mileage": 9000})
```

Attributes that aren't declared, and fields hidden from the form, are rejected with a field error.
