# Conformance

The conformance suite runs the same scenarios against both demo apps and checks what they produce against the
contract in `docs/protocol/`.

- `scenarios.json` lists the requests. A scenario names the languages it runs in, so a scenario in one language
  only tests that language.
- Each backend's test (`TestConformance` in `pulsar-go-demo`, `conformance` in `pulsar-rust-demo`) runs its
  scenarios on the seeded fleet and writes `{status, location, component, props}` to
  `captures/<language>/<name>.json`. `props` always includes `errors` and `flash`.
- `conformance.test.ts` checks two things: every capture with a `schema` validates against it, and the Go and Rust
  captures of a scenario in both languages are equal once parsed.

Run everything with:

```sh
node conformance/run.mjs
```

Without `PANEL_CAPTURE_DIR`, the backend tests write to a temporary directory and only check that every scenario
ran. `captures/` is generated and ignored by git.

If the two languages disagree, the bug is in the language that departs from the contract. Fix it there, starting
with a failing test in that language.
