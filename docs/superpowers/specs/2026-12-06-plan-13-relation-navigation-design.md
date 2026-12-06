# Plan 13: Getting around related records

## Intent

The user asked how Pulsar should handle nested relationships: "like filament has nested relation managers, I don't
want them to go that crazy." After researching Nova, they asked for its approach: one level of relation cards per
page, with clicking through to go deeper. The click-through should feel connected:

- breadcrumbs that keep the trail;
- collapsible relation cards and tabs;
- creating a related record in a pop-up;
- the cards the fleet demo is missing.

Many-to-many with attach and detach is the same request, but it is Plan 14.

## Goals

- **Breadcrumbs.** Resource pages show where a record lives, worked out from each record's parent link: `Companies /
  Acme / O'Hare Garage / FLT-0007`. The user picked this over following the clicked path because it works on reload,
  shared links and bookmarks.
- **Collapsible cards.** Every relation card can be collapsed and expanded, and the browser remembers the choice. A
  developer can mark a card to start collapsed, and then it doesn't load until it's opened.
- **Tabs.** A developer can group relation cards into one tabbed card. Only the open tab loads.
- **Create in a pop-up.** A relation card's "Create" button opens the create form in a dialog, with the parent locked.
  Saving keeps the admin on the parent page and refreshes the card.
- **Demo cards.** Vehicles and drivers list their reservations, and companies list their users.
- Go and Rust pages stay identical, and conformance proves it.

## Non-goals

- Nested relation tables: grandchildren inside a parent's card. Depth stays one level.
- Breadcrumbs that follow the clicked path.
- Many-to-many, attach and detach: Plan 14.
- Creating a parent from inside a BelongsTo select (Nova's `showCreateRelationButton`).
- Editing in a pop-up, and deleting from a relation card.
- Breadcrumbs on dashboards, tokens and other non-resource pages, which keep their title.

## Anti-goals

- A breadcrumb that shows the title of a record the admin cannot view.
- A redirect after a pop-up create that can leave the panel, so no open redirect through `return`.
- One query per relation row to build breadcrumbs. Breadcrumbs cost at most one query per ancestor.
- Go and Rust differing in breadcrumbs, descriptors or which props are deferred or optional.

## Approaches

**Breadcrumbs**
1. **The record's parent chain (chosen by the user).** Walk a declared parent BelongsTo upward. It is deterministic,
   needs no URL state, and checks each ancestor against policies. Cost: a vehicle opened from a reservation still shows
   company › location.
2. **The clicked path.** Carry the trail in the URL. It matches the journey, but links get long and shared links carry
   the sender's path.
3. **Guessing the parent from the first BelongsTo.** Rejected because it's wrong for reservations, which belong to an
   executive, a vehicle and a driver.

**Lazy cards**
1. **Server-known: Inertia optional props for cards that start collapsed or sit in a hidden tab (chosen).** The server
   knows from the declaration, the client loads them with a partial reload when opened.
2. **Client-only collapse.** Every card still loads, which defeats the point on busy pages.

**Pop-up create**
1. **Reuse the create page's props in a dialog, and post with a `return` URL (chosen).** One form implementation;
   validation errors come back to the parent page as usual Inertia errors.
2. **A separate modal-form endpoint.** It duplicates the form payload, with no gain.

## Design

### 1. Parent links and breadcrumbs

**Declaring a parent**

| | Go | Rust |
| --- | --- | --- |
| Declare | `panel.BelongsTo("Location", "location_id", "locations").Parent()` | `Field::belongs_to::<LocationsResource>(…).parent()` |

**Boot checks**, failing boot with a clear message:
- at most one parent field per resource;
- the parent chain has no loop (A → B → A).

**Page prop `breadcrumbs`.** An array of `{ "label": string, "href": string | null }`. It is required on
ResourceIndex, Lens, ResourceDetail and ResourceForm, and added to their schemas. The last item is the current page
and has `href: null`.

| Page | Items |
| --- | --- |
| Index | `[Vehicles]` |
| Lens | `[Vehicles → index, Overdue]` |
| Detail | `[root resource label → its index, …each ancestor title → its detail, record title]` |
| Edit | the detail trail with the record title linked, then `Edit` |
| Create | `[Vehicles → index, New vehicle]` |
| Create with `via` | the parent record's detail trail, all linked, then `New vehicle` |

**The walk.** Start from the record, follow its parent field's value, and load that ancestor through the parent
resource's scoped query and View policy.
- Stop at the first ancestor that is null, missing, out of scope or fails View. Don't show it, or anything above it.
- The first item is the label of the topmost shown record's resource, linking to its index. When the admin fails that
  resource's ViewAny, `href` is null.
- Walk at most 5 ancestors.
- Cost: one query per ancestor shown.

Example: a vehicle detail page reads `Companies / Acme / O'Hare Garage / FLT-0007`.

**UI.** `PanelLayout` takes `breadcrumbs` and renders them in the existing `<nav aria-label="Breadcrumb">` in place of
the bare title, after the team switcher. Separators are `/`, linked items use `Link`, and the last item has
`aria-current="page"`. Pages without the prop keep showing the title.

### 2. Collapsible cards and tabs

**Declaring**

| | Go | Rust |
| --- | --- | --- |
| Start collapsed | `.Collapsed()` | `.collapsed()` |
| Group into tabs | `.Tab("Bookings")` | `.tab("Bookings")` |

- Both apply to every field shown as a relation card on the detail page: HasMany, MorphMany and the activity card.
- Relation descriptors gain `collapsed: boolean` and `tab: string | null`.
- Fields sharing a tab name render as one tabbed card. The card sits where the first member sits in field order, and
  its tabs follow field order.
- A tab group is collapsed when its first member is `Collapsed()`.

**Which props load when**
- A relation that is neither collapsed nor in a tab group is deferred, as today.
- Collapsed relations, and every tab's relation, are Inertia **optional** props (changed after the final review:
  a deferred first tab also loaded when the browser had remembered another tab):
  - Go `inertia.Optional`;
  - Rust `inertia::optional`.
- The page lists them nowhere, and the client fetches each with a partial reload (`only: ['relations.<attribute>']`)
  when opened.

**UI**
- Each card header gets a chevron button (`aria-expanded`).
- Open state is remembered in `localStorage` under `pulsar:relations:<resource key>:<attribute or tab name>`. The
  active tab is remembered under `pulsar:tabs:<resource key>:<tab name>`.
- On mount, a card that is open in storage but has no data yet loads itself. A remembered tab that isn't loaded loads
  itself.
- Collapsing a card that was loaded only hides it.

**Live props.**
- The server marks every `relations.<attribute>` prop live exactly as today, deferred or optional. That keeps the
  `liveProps` metadata the same whatever the user has open, and identical in Go and Rust.
- The client's live transport reloads only live props the page has loaded, meaning present in `page.props`.
- A collapsed card or hidden tab is never fetched by a broadcast. Once opened and loaded, it updates live like any other
  card.
- Tabs are a `role="tablist"` with a count beside each label once loaded.

### 3. Create in a pop-up

- When `create_href` is set, the card's "Create <singular>" button opens a dialog instead of navigating. A modified
  click (cmd or ctrl, or the middle button) still opens the full page, because the button stays a link.
- **The dialog fetches the create page's props.** It sends a `GET` to `create_href` with the `X-Inertia` and
  `X-Inertia-Version` headers, renders the same form component as ResourceForm (parent locked) and submits with the
  same form helper.
- **`return` parameter.** The submit adds `return=<parent detail path>`. Store accepts it only when it is a path inside
  the panel: it starts with the panel path followed by `/`, and has no scheme, host or `//`. Otherwise it's ignored.
- **On success** the response redirects to `return` with the usual toast. The parent page reloads, which refreshes the
  card. The dialog closes when its submit succeeds.
- **On validation failure** the response redirects back as today, and the errors show in the dialog.
- MorphMany cards have no create link, so no button.

### 4. Demo

**New cards**

| Resource | Card |
| --- | --- |
| Vehicles | `HasMany("Reservations", "reservations", "reservations", "vehicle_id")` |
| Drivers | `HasMany("Reservations", …, "driver_id")` |
| Companies | `HasMany("Users", "users", "users", "company_id")` |

**Parents**

| Resource | Parent field |
| --- | --- |
| Location | `company_id` |
| Vehicle | `location_id` |
| Driver | `location_id` |
| Reservation | `vehicle_id` |
| User | `company_id` |

**Collapsing and tabs**
- Vehicles: Reservations and Unavailabilities share the tab `Bookings`, and Activity is `Collapsed()`.
- Companies: Users is `Collapsed()`.

### 5. Contract and conformance

- **`docs/protocol`:**
  - `breadcrumbs` on the four page schemas;
  - `collapsed` and `tab` on relation descriptors;
  - examples updated;
  - `pulsar-ui/src/protocol.ts` regenerated.
- **New conformance scenarios:**
  - a vehicle detail page (breadcrumbs, tabs, the collapsed activity card);
  - a location edit page;
  - a vehicle create page `via` a location;
  - a user detail page for `admin@fleet.test`, whose company is null, showing a trail that stops at a null parent;
  - partial reloads of an optional tab relation and of a collapsed relation;
  - a pop-up store with a valid and with a foreign `return`.

### Verification

- Go and Rust feature tests for each of the following:
  - breadcrumbs per page kind;
  - the stop at a hidden ancestor: the test creates its own role (view reservations, vehicles and locations, but not
    companies) and a user holding it. The seeders stay as they are, so existing captures don't move;
  - boot failures for two parents and for a loop;
  - deferred versus optional props;
  - `return` accepted and rejected (`https://evil.test`, `//evil.test`, `/elsewhere`);
  - validation failure staying on the parent.
- UI tests for:
  - breadcrumbs rendering;
  - collapse and expand, with the storage key and the load on expand;
  - tab switching loading the tab;
  - the dialog fetching, submitting and closing, and showing errors.
- The full suites, clippy, and conformance with identical captures.

## Calls made (not the user's)

- The parent is explicit (`Parent()`), not guessed. Cost if wrong: one call per resource to add.
- Breadcrumbs stop at the first ancestor the admin can't view, and walk at most 5 ancestors. Cost if wrong: a shorter
  trail.
- A card that starts collapsed and every non-first tab are optional props, so they load when opened. Cost if wrong: a
  short wait on open.
- A tab group's collapsed state comes from its first member. Cost if wrong: an odd rule to document.
- Pop-up create reuses the create page through an Inertia `GET` with a `return` URL limited to the panel. Cost if wrong:
  a second request on open.
- Breadcrumbs cover resource pages only.
- Unloaded optional relations stay marked live on the server, and the client skips reloading props it hasn't loaded.
  Cost if wrong: client-side filtering in the live transport rather than server-side.
- The hidden-ancestor case is proven in feature tests with a test-made role. Conformance covers the null-parent stop, so
  the seeded users and roles don't change. Cost if wrong: one fewer conformance scenario.
- The demo's tab and collapse choices are listed under Demo.

## Left to the builder

- Component structure in `pulsar-ui` (a `RelationTabs` beside `RelationCard`, the dialog form), following the
  Laravel Cloud direction: crisp, dense and monochrome.
- How Go and Rust store the parent flag and walk the chain, as long as payloads match.
- The exact wording of boot error messages.
