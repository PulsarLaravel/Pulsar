# Showing the default sort: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to implement this plan
> task-by-task.

**Goal:** Every table reports and shows how it is ordered, including the default order.

**Architecture:** Default orders are declared on resources and lenses. Each backend computes the effective order and
always sends `sort: {field, direction, label, default}`. The UI marks the column, or names the order in the footer.

**Tech stack:** JSON Schema (docs/protocol), Go (pulsar-go), Rust (pulsar-rust), React (pulsar-ui), conformance runner.

**Spec:** docs/superpowers/specs/2026-12-07-default-sort-design.md (extends 2026-12-07-sorting-design.md)

## Global Constraints

- `sort` is never null on the index, lens and relation index. Its shape is exactly
  `{field: string, direction: "asc"|"desc", label: string, default: boolean, default_field: string,
  default_direction: "asc"|"desc"}`.
- Fallback order is `id desc`, label `"Newest first"`. `id asc` is labelled `"Oldest first"`.
- A scope never orders: its order is always replaced. A chosen sort gives the chosen column then `id desc`.
- With no chosen sort the order is: lens default or resource default, then `id desc` (unless any default column is
  `id`). Export, the AI/MCP list tool and global search use the same order.
- Declared order columns must be model columns. Validation fails at boot otherwise.
- Go and Rust produce identical props. Conformance stays fully green.
- UI: the default column gets the same arrow and `aria-sort` as a chosen one. A hidden default is named in the
  footer. Laravel Cloud look, both themes.
- Returning to the default removes `sort`/`direction` (or `<relation>_sort`/`<relation>_direction`) from the URL.

## Review Focus

- A resource default on a column hidden from the index: the footer names it, and no heading is marked.
- A lens default overriding a resource default, and a chosen sort overriding both.
- A relation card uses the related resource's default and reports it.
- A resource default ordering by `id asc` reports "Oldest first" with no duplicate `id` order.
- The default column toggles (opposite ↔ default); other columns cycle asc → desc → default, also after a reload onto
  a chosen sort.

---

### Task 1: protocol

- `docs/protocol/*.schema.json`: `$defs/sort` gains required `label` (string) and `default` (boolean). `sort` is no
  longer nullable on resource-index (lens inherits) and relationIndex.
- Update every example to carry a full sort. The index example shows a default `{field:"id", direction:"desc",
  label:"Newest first", default:true}` or a chosen sort. A lens example shows its declared default.
- README Sorting section: document the shape, the default order rules, `label` and the footer behaviour.
- Run `npm run protocol:types` in pulsar-ui and update test fixtures so `npx vitest run` and `npm run types:check`
  pass.
- Validate the examples with `node scripts/validate-protocol.cjs . <schema> < <example>`.
- Commit `feat(protocol): report the default sort`.

### Task 2: Go (package and demo)

- `Resource.OrderBy []Order`, validated like lens orders.
- One helper computes the effective order and the `sort` prop for the index, lens, relation index and export.
  `label` comes from the field's label, or `"Newest first"`/`"Oldest first"` for id, or the column in sentence case.
- Demo tests:
  - the default `sort` prop on the vehicles index (`id desc`, `Newest first`, default true);
  - the High mileage lens reporting `mileage desc` with label `Mileage`;
  - a chosen sort with `default:false`;
  - a resource declaring `OrderBy` (test-only override): rows and prop;
  - a resource default on a hidden column;
  - `id asc` labelled `Oldest first`;
  - a relation card with the related default.
- Commit `feat(pulsar-go): report the default sort`.

### Task 3: Rust (crate and demo)

- Mirror Task 2 exactly: a resource default-order declaration and `Lens::order_by(...)`.
- The demo lens moves its order out of the closure into `order_by`.
- Remove the lens-only `unordered()` special case, since a chosen sort now always replaces earlier orders.
- Port every Task 2 test.
- Commit `feat(pulsar-rust): report the default sort`.

### Task 4: UI

- ResourceTable marks the heading whose attribute equals `sort.field` (arrow and `aria-sort`) whether or not it is
  the default.
- The footer appends ` · <label>` (id), or ` · Sorted by <label>, ascending|descending` when `sort.field` isn't a
  visible column.
- The cycle follows the spec, including a heading that already shows the default.
- The relation card shows the same marking and footer.
- Tests for each, plus screenshots (default index, High mileage lens, light and dark) via Playwright on the Go demo.
- Run `npm run build` and commit the dist.
- Commit `feat(pulsar-ui): show the default sort`.

### Task 5: conformance

- Update the expectations of the existing sort scenarios.
- Add `vehicles-default-sort` (no params), `vehicles-lens-default-sort` and `location-detail-vehicles-default-sort`.
- Run `node conformance/run.mjs` fully green.
- Commit `test(conformance): the default sort`.

### Task 6: docs

- Both packages' resources.md Sorting sections: declaring a default order on a resource and a lens, what the table
  shows.
- fields.md if relevant.
- All four SKILL.md copies, kept identical in pairs.
- Commit `docs: the default sort`.
