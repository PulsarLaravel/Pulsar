# Plan 4a: Relationships and the remaining simple fields

Part of plan 4 (field breadth, relationships, filters, actions, lenses, metrics, dashboards), which the user split
into four plans on 2026-12-04: **4a relationships and simple fields**, 4b filters and lenses, 4c actions, 4d metrics
and dashboards. This is 4a. Read it alongside the main spec, `2026-12-04-pulsar-design.md`.

## Intent

Nova's resources are useful because they link to each other: a car shows its location, a location lists its cars,
and you create a car from the location you're looking at. Pulsar has none of that yet. The demo's "Location" field
is a `Select` with a hand-written options function that repeats the tenant filter, and that pattern is how tenant
leaks happen. 4a makes relationships first-class in both packages, the UI and the contract. Filters, actions,
lenses and metrics (4b–4d) all build on it.

The packages are the product (user, 2026-12-04). Demo work is limited to what proves each feature works.

## Goals

- **BelongsTo**, **HasMany**, **MorphTo** and **MorphMany** fields in `pulsar-go`, `pulsar-rust`, `pulsar-ui` and
  the contract.
- **Badge**, **Color** and **Decimal** fields.
- A **HasMany or MorphMany on a detail page is a full embedded index**, as in Nova (user choice A): its own search,
  paging and row actions, plus a "Create" button that starts the related form with the parent already chosen.
- Every resource has a **title**, used wherever another record links to it.
- Tenant safety comes from the related resource's own `Scope` and policies, with no per-field filter code.
- Go and Rust produce the same payloads; conformance proves it.

## Non-goals (4a)

- **Searchable BelongsTo** (type-ahead over a large table). 4a sends every option the user may pick, as `Select`
  does today. Fine for the demo's sizes.
- **BelongsToMany and pivot fields.** Nothing in the demo needs them yet.
- **Nullable BelongsTo** (an optional relation, e.g. a reservation's driver). Reservations arrive with actions in
  4c, which is the first place it's needed.
- **Editing MorphTo in a form.** The only polymorphic model is Unavailability, whose form needs editable
  timestamps, and editable timestamps raise the location-timezone question. Unavailabilities are created by the
  "Take car out of rotation" action in 4c. In 4a, MorphTo is shown on index and detail but not edited
  (*my call, see "Calls made"*).
- Sorting by, filtering by, or searching through a related record's columns. Filters are 4b.
- Image, file, tags and markdown fields: plan 5 (Spatie ports).

## Anti-goals

- A relation field that lets an admin read or pick a record their scope hides. That includes titles: a title is
  only shown for a record inside the related resource's scope.
- One query per row: titles for a page of rows load in one query per relation field.
- Go and Rust declaring the same relation in ways that produce different payloads.

## Approaches

**How BelongsTo gets its options.**
- *Chosen:* the field points at another registered **resource**. Its options are that resource's scoped query,
  labelled by its title, and validation checks the submitted id is inside that scoped query. Nova's model, and the
  only one where tenant safety needs no extra code.
- *Rejected:* keep an options function per field (today's `Select`). Every app repeats its tenant filter, and one
  mistake leaks records. `Select` stays for fixed lists like fuel type.

**How an embedded HasMany index loads** (user picked A, 2026-12-04).
- *Chosen, A:* each HasMany or MorphMany is an Inertia **deferred prop** on the detail page, carrying the same
  payload the index page uses. Search and paging do a **partial reload** with per-relation query params. One
  transport, a shareable URL, no new API surface, and conformance captures it like any page.
- *Rejected, B:* a separate JSON endpoint fetched by the UI (Nova's way). A second, non-Inertia API to secure,
  version and test in two languages, plus client state the URL doesn't hold.

**How a Go resource refers to another.** Go resources are package-level `var`s. Cars pointing at
`admin.Locations` while Locations points back at `admin.Cars` is an initialization cycle that Go refuses to
compile. So Go relation fields name the related resource by its **key** (`"locations"`), and the registry resolves
and checks every key **at boot**. Rust has no such cycle problem and uses the **type**
(`Field::belongs_to::<LocationsResource>`), checked at compile time. Both fail before serving a request.

## Design

### Resource title

| | Go | Rust |
| --- | --- | --- |
| Declare | `Title func(M) string` on `Resource` | `fn title(record: &Self::Model) -> String` on `Resource` |
| Default | `"{Name} #{id}"`, e.g. `Car #3` | same |

Demo titles: Location → name, Company → name, Driver → name, Car → `"{year} {make} {model} · {license_plate}"`,
Unavailability → `"{reason} {starts_at date}"`.

### BelongsTo

| | Go | Rust |
| --- | --- | --- |
| Declare | `panel.BelongsTo("Location", "location_id", "locations")` | `Field::belongs_to::<LocationsResource>("Location", Car::location_id)` |
| Checked | at boot: key registered, column exists, same user type | compile time: `R::User == Self::User`, column is the id type |

- **Index and detail value:** `{ "id": 1, "title": "Acme O'Hare Garage", "href": "/admin/resources/locations/1" }`.
  `href` is `null` when the related resource's `View` policy denies it. If the related record is outside the user's
  scope, the value is `{ "id": 1, "title": null, "href": null }` and the UI shows `#1`.
- **Titles load in one query per field per page:** collect the foreign keys and run one `WhereIn` through the
  related resource's scoped query.
- **Form value:** the id. **Options:** the related resource's scoped query, ordered by title, as
  `[{value, label}]` (same shape as `Select`).
- **Validation:** the id must exist in the related resource's scoped query. Otherwise use the existing
  `"The selected :attribute is invalid."` message, overridable with `Messages`/`messages` under the key `selected`.
- Searchable, required, visibility and messages work as on other fields.

### HasMany

| | Go | Rust |
| --- | --- | --- |
| Declare | `panel.HasMany("Cars", "cars", "location_id")` | `Field::has_many::<CarsResource>("Cars", Car::location_id)` |
| Checked | at boot: key registered, and the target declares a BelongsTo on `location_id` pointing back at this resource | compile time for types; at boot for the back-pointing BelongsTo |

The back-pointing BelongsTo is required, so the "Create" button always has a form field to fill in.

- **Visibility:** detail only. Never on index or form.
- **On the detail page:** prop `relations.<attribute>` (the attribute is the field's name, e.g. `cars`). It is
  **deferred**, so the detail page renders first and each relation loads after. Payload:

  ```json
  {
    "resource": { "key": "cars", "label": "Cars", "singular_label": "Car", "can_create": true },
    "fields": [ ...the target's index field descriptors, minus the BelongsTo pointing back... ],
    "rows": [ ...same row shape as the index page... ],
    "pagination": { "page": 1, "per_page": 10, "total": 4, "last_page": 1 },
    "search": "",
    "create_href": "/admin/resources/cars/new?via=locations&via_id=1"
  }
  ```

  `create_href` is `null` when the target's `Create` policy denies. The back-pointing column is left out of the
  rows because it would only repeat the parent.
- **Query:** the target resource's scoped query, plus `where <fk> = <parent id>`. The parent must pass its own
  `View` policy, or the whole detail page is already a 404.
- **Search and paging:** query params `<attribute>_search` and `<attribute>_page`. The UI requests them with an
  Inertia partial reload of `relations.<attribute>` only. **Ten per page** in relations, against 25 on the index.
- **Create from the parent:** `GET /admin/resources/cars/new?via=locations&via_id=1` pre-fills the BelongsTo that
  points at `locations` with `1` and marks it `locked` in the descriptor. The UI renders it read-only. The server
  ignores `locked` and validates as usual. After saving it redirects to the new record (unchanged), with a flash
  message.

### MorphTo (read-only in 4a)

| | Go | Rust |
| --- | --- | --- |
| Declare | `panel.MorphTo("Applies to", "unavailable", panel.MorphType("car", "cars"), panel.MorphType("driver", "drivers"))` | `Field::morph_to("Applies to", Unavailability::unavailable_type, Unavailability::unavailable_id).type_of::<CarsResource>("car").type_of::<DriversResource>("driver")` |

- Reads `<name>_type` and `<name>_id`. The type value is what the database stores (`car`, `driver`).
- **Descriptor:** `types: [{ "value": "car", "resource": "cars", "label": "Car" }, ...]`.
- **Value:** `{ "type": "car", "id": 4, "title": "...", "href": "..." }`, with the same scope and `null` rules as
  BelongsTo. A stored type outside the declared list is a server error, which surfaces a data bug.
- **Visibility:** index and detail. Never on a form in 4a. Boot check: each mapped resource is registered.

### MorphMany

| | Go | Rust |
| --- | --- | --- |
| Declare | `panel.MorphMany("Unavailabilities", "unavailabilities", "unavailable")` | `Field::morph_many::<UnavailabilitiesResource>("Unavailabilities", "unavailable")` |

Same as HasMany, except the target query adds `<name>_type = <this resource's morph value>` and the target's
MorphTo must list this resource. The "Create" link is always `null` in 4a, since MorphTo isn't editable.

### Badge

`panel.Badge("Status", "status").Map(map[string]string{"available": "success", "out": "info", "maintenance": "warning"})`
/ `Field::badge("Status", Car::status).map([("available", "success"), ...])`.

- Variants: `success`, `info`, `warning`, `danger`, `neutral`. Unmapped values show as `neutral`.
- Display-only by default: hidden from forms. Descriptor carries `map`. The value is the raw string.

### Color

`panel.Color("Color", "color")` / `Field::color("Color", Car::color)`.

- Value: `#rrggbb` lowercase.
- Server validation: `^#[0-9a-fA-F]{6}$`, stored lowercased, with message key `color`:
  `"The :attribute field must be a hex color like #1e3a8a."`.
- UI: a swatch with the hex on index and detail, and a native color input with a hex text box on forms.

### Decimal

`panel.Decimal("Rating", "rating").Places(2).Min("0").Max("5")` / `Field::decimal("Rating", Driver::rating).places(2)...`.

- **Value is a string** (`"4.92"`), so precision survives JSON.
- Server validation: parses as a decimal, has at most `places` decimal digits, and lies within min/max. Message
  keys: `type` (`"must be a decimal number"`), `places` (`"may have at most :places decimal places"`), and the
  existing `min`/`max`.
- Binds `numeric.Decimal` (Go) and `laravel::numeric::Decimal` (Rust).
- Descriptor: `places`, and `min`/`max` as strings.

### Contract changes (`docs/protocol/`)

- `component` gains `belongs_to`, `has_many`, `morph_to`, `morph_many`, `badge`, `color`, `decimal`.
- New descriptor properties: `resource` (target key), `locked`, `types`, `map`, `places`. `min`/`max` become
  `number | string`.
- New value shapes: `relatedValue` (`{id, title, href}`) and `morphValue` (`{type, id, title, href}`).
- `resource-detail` gains an optional `relations` object of `relationIndex` payloads.
- The examples are updated, the TypeScript types are regenerated, and the README documents each component.
- Contract version stays `v0`: everything is additive.

### UI (`pulsar-ui`)

- One component per new field type, each with Index, Detail and Form where applicable. BelongsTo forms use the
  existing native select. Locked renders as read-only text plus a hidden input.
- `ResourceDetail` renders a card per relation below the record. Each card holds the **existing index table and
  pagination components**, reused rather than copied, plus a search box and a "Create {singular}" button. Each
  card loads through `<Deferred>`, with a skeleton fallback.
- `ResourceIndex` and `ResourceDetail` show BelongsTo and MorphTo values as links when `href` is set.

### Demo (only what proves the features)

| Resource | Change |
| --- | --- |
| Companies (new) | Super admins see all; company admins see only their own and can't create. Title = name. HasMany Locations. |
| Locations (new) | BelongsTo Company. HasMany Cars, HasMany Drivers. Title = name. Same tenant rules as Cars. |
| Cars | Location → BelongsTo. Color → Color. Status → Badge. MorphMany Unavailabilities. The demo's `location_options` and `Select` for location are deleted. |
| Drivers | Location → BelongsTo. Rating → Decimal. Status → Badge. MorphMany Unavailabilities. |
| Unavailabilities (new) | Read-only (policy denies create, update and delete). MorphTo "Applies to", reason badge, starts/ends datetime, notes. |

### Verification

- **Package unit tests** for descriptors, boot checks (unknown key, missing back-pointing BelongsTo, bad morph
  type), Color/Decimal validation and messages.
- **Demo feature tests, both languages:**
  - BelongsTo value and title, and the `null` href/title cases.
  - A company admin can't submit another company's location.
  - The Location detail's `cars` relation: rows, search, paging, scope.
  - The pre-filled and locked create form.
  - The MorphTo value on an Unavailability.
  - MorphMany on a Car.
  - Color and Decimal round-trips and errors.
  - One query per relation field per page, checked with each framework's query log or counter.
- **UI tests** for each new component, the relation card (search, paging, create link, deferred fallback) and
  the locked field.
- **Conformance:** new scenarios for Location detail with its relations, Car index (BelongsTo, Badge, Color),
  Driver detail (Decimal), Unavailability index (MorphTo), and the pre-filled create form, compared across Go and
  Rust.
- Docs (`resources.md` in both packages) and the `building-pulsar-panels` skill list every new field. The skills
  are reinstalled into the demos. The smoke script passes.

## Calls made (not the user's)

- MorphTo is read-only in 4a. Editing it waits for editable timestamps, which arrive with actions in 4c.
- Nullable BelongsTo and searchable BelongsTo are deferred.
- Relations show 10 rows per page.
- The back-pointing column is left out of relation rows.
- Create-from-parent returns to the new record, not the parent.
- A related record outside the user's scope shows as `#id` with no link.
- Car titles read `"2024 Volvo XC90 · NEW-0001"`.

## Builder notes (from the pre-plan read-through)

- **Deferred props need nothing new.** Both panels render through the framework's Inertia (`inertia.Render` in
  `pulsar-go/inertia.go`, `inertia::render` in `pulsar-rust/src/pages.rs`), which already supports `inertia.Defer`
  and `inertia::defer` and partial reloads.
- **Query counting.** Go has a `QueryListener` (`db` options, see `database.md` "Listening for queries"). Rust has
  `db::listen`. Use them in the one-query-per-field tests.
- **Conformance and deferred props.** A first visit omits deferred props, so relation scenarios also send a
  partial-reload request (`X-Inertia-Partial-Data: relations.cars`). `scenarios.json` gains a field for it.
- **Rust morph type.** `unavailable_type` is a `MorphType<Unavailable>` enum, not a string. The MorphTo field
  converts it to the stored value (`car`, `driver`) through the model's morph map.
- **Go type erasure.** `ResourceDefinition` gains the internal methods relation fields need: scoped titles for a set
  of ids, scoped options, "id is in scope", and relation index payloads. They stay unexported.

## Left to the builder

- Internal type erasure for relation fields in Rust (`Field<M, U>` holding a target resource).
- Exact names of the Rust builder methods beyond the sketches, kept idiomatic.
- How the Go registry passes resolved targets to fields at boot.
- Skeleton and card styling within shadcn defaults.
