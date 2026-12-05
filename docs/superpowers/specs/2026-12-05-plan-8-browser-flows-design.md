# Plan 8: Browser flows

The main spec's conformance suite has two levels. The contract level (HTTP captures compared between Go and Rust)
exists. The **UI level** doesn't: "Playwright flows covering create a reservation, an availability conflict,
check-out and check-in, a lens, a metric, the AI panel confirm flow (with a stubbed model) and MCP tool calls."
Plan 8 adds it: one set of flows, run in a real browser against both demos, so a difference between Go and Rust that
only shows in the browser fails a test.

## Decisions

- 2026-12-05: the user said "keep going"; the calls below are mine, in the same dive-in mode as plans 5–7d.
- **Create a reservation:** the panel has no way to create one (reservations change only through actions, by
  design since 4c). The flow that creates a record through the UI is **Take car out of rotation**, which creates an
  Unavailability; it stands in for "create".

## Harness

- `conformance/e2e/`, Playwright Test 1.65 (it matches the Chromium build already cached on this machine), Chromium
  only. Run with `npm run e2e` in `conformance/`. It stays out of `run.mjs`, which stays fast; the final report of
  each plan names both.
- Two projects, `go` and `rust`, run the same spec files. Each project's server is started by Playwright's
  `webServer` from a script that:
  - points `DATABASE_URL` at a scratch SQLite file under the OS temp dir (never the dev database),
  - runs `migrate:fresh` and seeds `fleet` and `demo-admin`,
  - serves on a fixed port (Go 8791, Rust 8792), with `ADMIN_AI_PROVIDER=anthropic`, a dummy key and
    `ANTHROPIC_BASE_URL` at the stub model.
- **Stub model:** a small Node server (port 8790) that speaks the Messages API's streaming format. It answers from a
  script keyed by the admin's message: the first call returns a `tool_use`; a call whose last message holds a
  `tool_result` returns a closing text. It records requests so a test can check what the panel sent.
- Workers: 1 per project (flows mutate the shared seeded database); flows within a project run in order and each
  uses records no other flow touches.

## Provider change (both cores)

- `FromEnv` reads `ANTHROPIC_BASE_URL` (the official SDKs' variable) and passes it as the base URL; empty keeps the
  default. Tested in both cores.

## Flows

1. **Metric:** sign in as `admin@fleet.test` / `password`; the dashboard shows the fleet overview's metric cards.
2. **Lens:** the drivers page's "Licenses expiring in 60 days" lens opens and lists its rows.
3. **Check-out and check-in:** on reservation 13, Check out (odometer, fuel) shows "Check out: done." and the status
   becomes active; Check in with a damage photo shows "Check in: done." and the photo appears on the page.
4. **Availability conflict:** on reservation 20, Assign driver with a driver from another location shows
   "That driver is based at another location." in the dialog; then a free driver succeeds.
5. **Create (take out of rotation):** on car 3, Take car out of rotation creates an Unavailability that the
   unavailabilities list shows.
6. **AI confirm:** on reservation 16 (pending, driver Grace Kim), the admin asks the assistant to remove the driver;
   the stub calls `reservations_remove_driver`; the confirmation card appears; Confirm runs it; the closing text
   appears; after a reload the page shows no driver.
7. **MCP:** a token created on the Tokens page calls `tools/list` and `tools/call` (`cars_get`) over `/admin/mcp`.

Assertions are the same text in both projects; nothing reads a language-specific value.

## Non-goals

- Visual comparison (screenshots), other browsers, CI wiring.
