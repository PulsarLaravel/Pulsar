# Plan 7a: Global search

The main spec's goals list "search" among the Nova-level features. Each resource's list page can already search its
own records; 7a adds Nova's global search: one box that finds records across every resource.

## Decisions

- 2026-12-05: the user said "keep going"; the calls below are mine, in the same dive-in mode as plans 5 and 6.

## Intent

An admin types "FLT-0004" or "Priya" into the search box at the top of the sidebar and jumps straight to the car or
driver, without first choosing the resource.

## Goals

- **A search box** at the top of the sidebar on every signed-in page. `/` focuses it. Typing at least two characters
  shows results grouped by resource; arrow keys move through them, Enter opens one, Escape closes the list.
- **Same rules as the list pages.** A resource takes part when the admin passes its `view_any` and it has searchable
  fields. Its Scope applies, and a record is shown only if its `view` policy allows, since every result links to the
  detail page.
- **At most 5 results per resource**, newest first, in navigation order, matching the list page's search (any
  searchable field, case-insensitive substring, `%` and `_` literal).
- **Opt out per resource.** Go `Resource.HideFromGlobalSearch`, Rust `const GLOBALLY_SEARCHABLE: bool = true`.
- **Identical payloads** in Go and Rust.

## Non-goals

- Ranking, fuzzy matching, search engines. A tool for agents (the per-resource search tools already cover them).

## Endpoint

`GET {panel}/search?q=...` (signed in, JSON):

```json
{
  "query": "flt-0004",
  "groups": [
    {
      "resource": {"key": "cars", "label": "Cars"},
      "results": [{"id": 4, "title": "2024 Tesla Model 3 · FLT-0004", "href": "/admin/resources/cars/4"}]
    }
  ]
}
```

- `q` is trimmed; under two characters answers `{"query": q, "groups": []}`.
- Groups without results are left out.

## Proof

- Each language's tests: grouping and order, the 5 cap, scope (a coordinator never sees another company's cars),
  view-refused records left out, resources without searchable fields or opted out left out, `view_any` refused
  resources left out, short queries, LIKE characters.
- Conformance: the admin's and the coordinator's results for the same query, and a short query.
- UI tests: debounced fetch, grouped rendering, keyboard navigation, `/` focus.
