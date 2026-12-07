# Working on Pulsar

Pulsar is an admin panel for Laravel Go and Laravel Rust that aims for full Laravel Nova parity. This file is for
people and agents changing Pulsar itself. If you are building an app *with* Pulsar, read the package guides instead
(`pulsar-go/docs/`, `pulsar-rust/docs/`, starting at `installation.md`).

## How the pieces fit

```
docs/protocol/*.schema.json        the contract: one JSON Schema per Inertia page
        │
        ├── pulsar-go/   ─┐        two backends that emit the same props for the same request
        ├── pulsar-rust/ ─┤
        │                 └── dist/   the UI bundle, copied in by pulsar-ui's build and embedded in the binary
        └── pulsar-ui/              one React + shadcn bundle that renders any page from its props
                │
conformance/    runs the same scenarios on both demos, validates against the schemas, diffs Go vs Rust
```

- **The UI is server-driven.** Backends describe each screen (fields, columns, actions, relation cards). `pulsar-ui`
  renders those descriptions and has no knowledge of any one app. A new kind of screen element goes into the protocol
  first.
- **Go and Rust must agree.** For the same scenario, the props they produce must be equal once parsed as JSON. If they
  differ, the language that departs from `docs/protocol/` has the bug.
- **The packages are named `panel`** (Go module `panel.local/panel`, Rust crate `panel`) until the published names are
  settled. In prose, call it "Pulsar".
- **Optional integrations** follow Spatie's packages: permission, activity, markdown, tags, media, spreadsheets and
  translatable. In Go each is a subpackage (`pulsar-go/permission`, ...). In Rust each is a `spatie-*` cargo feature.
- **The demos** (`pulsar-*-demo`) are the same fleet-manager app, with vehicles, reservations, drivers and locations.
  Each uses its package through a local path. Their tests are the main integration suite.

## Adding a feature

Recent history shows the order. Follow it, and commit each layer on its own:

1. Spec and plan in `docs/superpowers/specs/` and `docs/superpowers/plans/`. Check Nova's docs for the behaviour.
2. `feat(protocol)`: change the schemas and examples in `docs/protocol/`, then run `npm run protocol:types` in
   `pulsar-ui` to regenerate `src/protocol.ts`.
3. `feat(pulsar-go)` and `feat(pulsar-rust)`: the same API in both, each with tests in its demo.
4. `feat(pulsar-ui)`: render it, then run `npm run build`. The build also copies `dist/` into both packages.
5. `test(conformance)`: add scenarios to `conformance/scenarios.json`.
6. `docs`: update the guide in **both** `pulsar-go/docs/` and `pulsar-rust/docs/`. If the feature adds a guide or
   changes a rule, update both copies of `skills/building-pulsar-panels/SKILL.md` too.

## Commands

| What | Where | Command |
| --- | --- | --- |
| Go package and demo tests | `pulsar-go`, `pulsar-go-demo` | `go test ./...` |
| Rust crate and demo tests | `pulsar-rust`, `pulsar-rust-demo` | `cargo test` |
| UI tests, types | `pulsar-ui` | `npm test`, `npm run types:check` |
| Build the UI into both packages | `pulsar-ui` | `npm run build` |
| Contract check, both languages | repo root | `node conformance/run.mjs` |
| Browser flows (Playwright) | `conformance` | `npm run e2e` |
| Run a demo locally | `pulsar-*-demo` | `npm run dev` (air / nodemon rebuild when the package changes) |

Seed data lives in `docs/fleet-seed.json`. Run `node scripts/sync-fleet-seed.mjs` after you edit it, which embeds it
into both demos' seeders.

## Rules

- **Never wipe a dev database by accident.** The demos read `DATABASE_URL` (`sqlite:storage/...`), not `DB_DATABASE`.
  Before `migrate:fresh` or `db:wipe`, point `DATABASE_URL` at a scratch file and confirm it with `migrate:status`.
- **Change both languages in the same piece of work.** A feature in one backend only is unfinished. A scenario may be
  limited to one language only when the difference is intentional.
- **Don't hand-edit `dist/`** in either package. It is build output from `pulsar-ui`.
- **The UI looks like Laravel Cloud**: monochrome zinc, dense (48px header, 36px rows, 32px controls), hairlines
  rather than shadows, small corners, colour only for status. No Material-style rounded pills. Clicking a row opens
  its record.
- **Every card collapses.** A bordered card with a title (Details, relation cards, tab groups, metric cards) has a
  chevron toggle on its title, and the browser remembers the choice per resource or dashboard in `localStorage`. A new
  kind of card uses `RelationShell` or `useStoredOpen` from `pulsar-ui/src/components/RelationShell.tsx`.
- **Both themes.** New UI must read in light and dark: use theme tokens (`bg-background`, `text-muted-foreground`, ...)
  and add a `dark:` variant to any fixed colour. The dark palette is neutral zinc, like the light one, with no blue tint.
- **Server-side checks on every path.** Policies, `Scope` and validation run on reads and writes alike, whether the
  request comes from a form, an action, a tool, MCP or the AI panel. A new entry point must reuse them.
- **Fields are declared explicitly.** Nothing is readable or writable unless a resource declares it.
- **Timestamps** in props are RFC 3339 UTC with a `Z` suffix, to the second. Backends format them and never pass a
  database string through.
- Commit straight to `main`.

## Where to look

| Question | Read |
| --- | --- |
| Why Pulsar is built this way | `docs/superpowers/specs/2026-12-04-pulsar-design.md` |
| A past feature's decisions | `docs/superpowers/specs/<date>-plan-<n>-*-design.md` |
| The exact props of a page | `docs/protocol/README.md`, then the page's schema and example |
| MCP and the AI panel wire format | `docs/protocol/mcp.md`, `docs/protocol/ai.md` |
| How conformance scenarios work | `conformance/README.md` |
| The public API, by topic | `pulsar-go/docs/*.md` (the Rust guides mirror them) |
| A worked example of any feature | `pulsar-go-demo/admin/`, `pulsar-rust-demo/src/admin/` |
