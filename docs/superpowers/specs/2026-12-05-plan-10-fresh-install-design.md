# Plan 10: Installing into a fresh app

The main spec's first goal: "A developer installs Pulsar into a `laravel new --go` or `--rust` app with one
dependency and one line of registration." The demos are built around Pulsar, so nothing proves the goal. Trying it on
the untouched `laravel new` apps kept in the first commit (e1d99b6, `laravel-go-test` and `laravel-rust-test`)
showed the gap: with only the registration line, a signed-in user gets a 403, because the panel refuses everyone when
no gate is configured.

## Decisions

- 2026-12-05: the user said "keep going, we can iterate later"; the calls below are mine.

## Default gate (both cores)

- With no gate configured, any signed-in user may enter **when the app environment is `local`** (Nova's default).
  Every other environment refuses as today. A configured gate always decides.

## The proof: fresh-install flows

- Two Playwright projects, `fresh-go` and `fresh-rust`, in `conformance/` (`npm run e2e` runs them with the others).
  A start script extracts the scaffold from e1d99b6 into the OS temp directory and applies **only the documented
  install**:
  - Go: `require` + `replace` in `go.mod`, and `Packages: []laravel.Package{panel.New()}` in `bootstrap/app.go`.
  - Rust: the `panel` dependency, and `providers.add(panel::PanelServiceProvider::<User>::new().replacing_inertia::<HandleInertiaRequests>())`
    plus `auth.discover("panel")` (the framework doesn't let a provider add auth pages, so Rust needs this second line).
  - then `.env` from `.env.example`, `key:generate`, a scratch `DATABASE_URL`, `migrate`, `db:seed`, `serve`.
- Flow: a guest is sent to the sign-in page; the scaffold's seeded user (`test@example.com` / `password`) signs in and
  lands on the panel home with the default name "Admin"; they sign out.
- The install docs gain a "Quick start" with exactly these lines.

## Non-goals

- Publishing the packages; the `replace`/path dependency stays until names are settled.
