# Conformance

The conformance suite runs the same scenarios against both demo apps and checks what they produce against the
contract in `docs/protocol/`.

- `scenarios.json` lists the requests. A scenario names the languages it runs in, so a scenario in one language
  only tests that language.
- Each backend's test (`TestConformance` in `pulsar-go-demo`, `conformance` in `pulsar-rust-demo`) runs its
  scenarios on the seeded fleet and writes `{status, location, component, props}` to
  `captures/<language>/<name>.json`. `props` always includes `errors` and `flash`.
- A scenario with `partial` (for example `["relations.cars"]`) is sent as an Inertia partial reload of
  `Panel/ResourceDetail` asking for only those props, the way a detail page loads its deferred relations.
- A scenario with `before` (a list of `{as, method, path, json}`) makes those requests first, each as its own signed-in
  browser, so the capture sees what they wrote but none of their session. The activity scenarios use it to have
  something logged.
- A scenario with `bearer` (`{as, team}`) issues an API token for that user and team and sends it as
  `Authorization: Bearer`. A JSON-RPC answer is captured whole under `props.rpc`.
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
