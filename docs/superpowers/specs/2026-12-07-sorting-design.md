# Sortable columns

## Why

Clicking a column heading in any Pulsar table should sort by that column, as in Nova. With the showcase seed at tens of
thousands of reservations, sorting is also one of the clearest ways to show that the panel stays fast at volume.

## Behaviour (Nova parity)

- Every field backed by a column is sortable **by default**: text, number, date/datetime, select, boolean, and
  `belongs_to` (sorts by the foreign key, as Nova does). A resource turns sorting off for one field with Go
  `.Sortable(false)` / Rust `.sortable(false)`. Fields with no column to sort by (computed values, `has_many`,
  `morph_many`, `morph_to`, files, tags, and translatable fields, whose column holds JSON) are never sortable, and
  need no flag. *(The user's call: Nova makes sorting opt-in, Pulsar makes it opt-out, so every table sorts out of
  the box.)*
- Clicking a sortable heading cycles **ascending → descending → back to the default order** (Nova's three-state
  cycle). The active column shows an up or down arrow. Other sortable headings show a faint up/down icon on hover, so
  it's obvious which ones respond. Non-sortable headings don't change.
- Sorting keeps the current search and filters and goes back to page 1.
- Ties are broken by `id` descending, so paging through a sorted list never repeats or skips a row.
- The default order (no sort chosen) stays `id` descending, unless the resource or lens declares one (see
  2026-12-07-default-sort-design.md).

## Where it applies

- Resource index and lens pages.
- Relation cards on detail pages (the `has_many` / `morph_many` tables), each card sorting on its own.
- Export follows the index's current sort.

## Protocol

- Field descriptor: `sortable: boolean`.
- Index and lens: query params `sort=<attribute>&direction=asc|desc`. Relation cards: `<attribute>_sort` and
  `<attribute>_direction`, matching the existing `<attribute>_search` and `<attribute>_page`. A partial reload, like
  card search.
- Props: `sort: {field, direction} | null` on the index/lens payload and on each relation index. `null` means the
  default order.
- An unknown field, a field that isn't sortable, or a direction other than `asc`/`desc` is ignored (the default order
  applies and `sort` is `null`), the same way unknown filter params are.
- Sorting runs inside the same scoped, policy-checked query as the index. It never widens what the user can see.

## Demo

Every column in both demos sorts by default. Each demo turns it off on one field, to show and test the switch (the
vehicle `notes` markdown field, if it is on the index, or another long-text field).

## Order of work

Spec → plan → protocol → Go → Rust → UI → conformance → docs, as AGENTS.md lays out.

## Left to the builder

- The exact arrow icons (Lucide `ArrowUp`, `ArrowDown`, `ChevronsUpDown`).
- Whether a heading's `aria-sort` is set on the `th` (it should be).
