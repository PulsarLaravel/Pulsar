# Showing the default sort

## Why

Clicking a heading sorts a table and marks the column with an arrow. With no click, the table still has an order:
newest first, or a lens's own order such as High mileage's mileage desc. That order is invisible today. The page's
`sort` prop is `null` and nothing on screen says how the rows are ordered. The user asked: "the default sort isn't
highlighted so how will we know what is the thing that it's sorted by?"

## What changes

1. **The order is declared, never hidden in a query.**
   - A resource can declare its default order. Go: `Resource.OrderBy []panel.Order`, the same `panel.Asc`/`panel.Desc`
     type lenses already use. Rust: the matching declaration on the `Resource` trait and a `Lens::order_by(...)`
     builder.
   - A Rust lens no longer orders inside its query closure. The demo's High mileage lens declares `mileage desc`.
   - With nothing declared, the default order is `id desc` (newest first), as today.
   - Every declared column must exist on the model. Boot validation fails otherwise, as Go already does for lenses.
2. **The server always reports the effective order.**
   - `sort` is never `null`. It becomes `{field, direction, label, default, default_field, default_direction}`:
     - `field`: the attribute of the first order column (`"id"` for the fallback).
     - `direction`: `asc` or `desc`.
     - `label`: the declared field's label. For `id` it is `"Newest first"` (desc) or `"Oldest first"` (asc). For a
       column with no declared field it is the column name in sentence case.
     - `default`: `true` unless a valid sort came from the request.
     - `default_field` and `default_direction`: the default order's first column and direction, always present, so
       the UI can return to it while a chosen sort is showing.
   - This applies to the index, lenses and relation indexes. A relation index uses the related resource's default
     order.
   - A scope narrows rows and never orders them: any order a scope (or Rust `R::query()`) adds is always replaced, so
     the reported `sort` is always true. Ordering is declared with `OrderBy`.
   - When a sort is chosen the order is the chosen column followed by `id desc`.
   - With no chosen sort, the order is the lens default (on a lens) or the resource default, then `id desc` as the
     tiebreak, omitted when any default column already is `id`.
   - Export, the AI/MCP list tool and global search follow the same effective order (global search and the list tool
     always use the default, since they take no sort).
3. **The UI shows it.**
   - When `sort.field` is a visible sortable column, that heading shows its arrow and `aria-sort`, whether the order
     is the default or chosen.
   - When it isn't a visible column, the footer reads `Showing 1–25 of 2,674 · Newest first` (the `label`). For a
     non-id hidden column it reads `· Sorted by <label>, ascending|descending`.
   - Clicking a heading that isn't the default column cycles asc → desc → back to the default.
   - Clicking the default column toggles between the opposite direction and the default (default desc: asc →
     default), so every click visibly reorders the rows.
   - A default on a visible column that can't be sorted is named in the footer, since its heading has no button.
   - Returning to the default removes `sort` and `direction` from the URL.

## Non-goals

- Showing multi-column default orders. `sort` reports the first column only.
- Sorting by a related record's title.

## Approaches considered

- **Always report the order, declared on resources and lenses** (chosen). It is explicit, works in both languages,
  and removes the Rust lens `unordered()` special case.
- **The UI assumes "newest first" when `sort` is null.** This is wrong for lenses and for resources that order by
  something else, and the UI can't know the order.
- **The backend inspects the query builder's ORDER BY.** Rust closures can't be introspected reliably, and it
  couples the protocol to builder internals.

## Left to the builder

- Exact Rust signatures. Mirror Go, following the crate's existing builder style.
- The footer's wording for directions on non-id columns, kept short.
