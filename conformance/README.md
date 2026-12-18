# Conformance

The conformance suite runs the same scenarios against both demo apps and checks what they produce against the
contract in `docs/protocol/`.

- `scenarios.json` lists the requests. A scenario names the languages it runs in, so a scenario in one language
  only tests that language.
- Each backend's test (`TestConformance` in `pulsar-go-demo`, `conformance` in `pulsar-rust-demo`) runs its
  scenarios on the seeded fleet and writes `{status, location, component, props, live_props, deferred_props}` to
  `captures/<language>/<name>.json`. `props` always includes `errors` and `flash`. `deferred_props` lists each
  deferred group's props in sorted order, so a relation that is optional, such as a collapsed card, is missing
  from it.
- A scenario with `partial` (for example `["relations.vehicles"]`) is sent as an Inertia partial reload of
  `Panel/ResourceDetail` asking for only those props, the way a detail page loads its deferred relations.
- A scenario with `before` (a list of `{as, method, path, json}`) makes those requests first, each as its own signed-in
  browser, so the capture sees what they wrote but none of their session. The activity scenarios use it to have
  something logged.
- A scenario with `bearer` (`{as, team}`) issues an API token for that user and team and sends it as
  `Authorization: Bearer`. A JSON-RPC answer is captured whole under `props.rpc`.
- A `text/csv` answer, such as an export, is captured as its body under `props.csv`. Timestamps in it compare as
  equal, as they do in props.
- `conformance.test.ts` checks three things: every capture with a `schema` validates against it, every `partial`
  capture holds the props it asked for, and the Go and Rust captures of a scenario in both languages are equal once
  parsed. `panel.name` and MCP's `serverInfo.name` are left out of that comparison, since each app names its own panel;
  `mcp_url` is compared by path, and a tool's text content is compared as the JSON it holds.

Run everything with:

```sh
node conformance/run.mjs
```

Without `PANEL_CAPTURE_DIR`, the backend tests write to a temporary directory and only check that every scenario
ran. `captures/` is generated and ignored by git.

If the two languages disagree, the bug is in the language that departs from the contract. Fix it there, starting
with a failing test in that language.

## Browser flows

`npm run e2e` (in `conformance/`) runs the main spec's UI-level flows in Chromium against both demos, with the same
assertions for each:

- the dashboard's metrics, a lens, check-out and check-in with a damage photo, an assignment refused by the location
  rule and then made, taking a vehicle out of rotation (the UI's "create" flow: reservations are only created by the fleet
  rules), the assistant's confirm flow, and MCP calls with a token made on the Tokens page.

How it runs:

- `e2e/serve.mjs go|rust` builds the demo, points `DATABASE_URL` at a scratch SQLite file in the OS temp directory,
  migrates it fresh, seeds it and serves on 8791 (Go) or 8792 (Rust). It refuses to migrate a database that already
  has migrations, so a misconfigured run can't wipe a dev database.
- `e2e/stub-model.mjs` (port 8790) answers the Messages API's streaming format: a `reservations_remove_driver` tool
  call first, then a closing text once it sees a tool result. Both demos reach it through `ANTHROPIC_BASE_URL`.
- `e2e/fresh.mjs go|rust` rebuilds the untouched `laravel new` apps kept in commit e1d99b6 in the OS temp directory,
  applies only the install documented in each package's Quick start, and serves them on 8795 (Go) and 8796 (Rust).
  `fresh.e2e.ts` signs in with the scaffold's own seeded user and signs out. A changed scaffold file fails the script
  loudly instead of skipping a step.
- Playwright starts all five servers; one worker runs the flows in order, each on its own records.

Playwright is pinned to 1.65.2, whose Chromium build may already be cached; otherwise run `npx playwright install
chromium` once. The browser flows aren't part of `node run.mjs`, which stays the fast contract run.
