# Pulsar

Pulsar is a free, open-source, AI-forward admin panel for Laravel Go and Laravel Rust, in the spirit of Laravel
Nova. It offers resources, fields, filters, actions, lenses and metrics. It also has an AI panel on every resource
and an MCP server, and both share one tool registry. Both packages render the same React + shadcn UI through
Inertia. Code uses the neutral identifier `panel` until published package names are settled.

```
lap/
├── docs/               design docs, plans, the JSON contract
├── pulsar-ui/          React + TypeScript + shadcn/ui + Inertia bundle (shared by both packages)
├── pulsar-go/          Go package (Laravel Go)
├── pulsar-go-demo/    fleet-manager demo app, `laravel new --go`, uses ../pulsar-go
├── pulsar-rust/        Rust crate (Laravel Rust)
└── pulsar-rust-demo/  fleet-manager demo app, `laravel new --rust`, uses ../pulsar-rust
```

## Docs

- **Building an app with Pulsar:** `pulsar-go/docs/` or `pulsar-rust/docs/`, starting with `installation.md`. Agents
  can install a skill that points at the docs for the installed version: `laravel panel:skills`.
- **Working on Pulsar itself:** `AGENTS.md`. It covers how the pieces fit, the order for adding a feature, commands and
  rules.
- **The UI contract:** `docs/protocol/README.md`.
- **The design:** `docs/superpowers/specs/2026-12-04-pulsar-design.md`.
