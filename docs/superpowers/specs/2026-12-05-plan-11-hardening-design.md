# Plan 11: Hardening

With the main spec built and the install proven, plan 11 clears what earlier plans left behind that is a real defect
or a warning a user would see, rather than new features.

## Decisions

- 2026-12-05: the user said "keep going"; the calls below are mine.

## 1. Warnings

- `pulsar-rust` builds clean under Clippy with every feature: the seven current warnings are fixed (an `Iterator::last`
  on a double-ended iterator, a redundant rebinding, two no-op error conversions, a collapsible `if`, a complex type
  given a name).
- The Rust demo's tests build clean. One warning is a real bug: `tests/panel_anthropic.rs` drops its HTTP fake at
  once, so the "reports API errors" test never used the fake. It binds the fake and asserts the request reached it.

## 2. Field rules (both cores)

- `Rule` on a field adds the app's own check after the built-in ones: Go `.Rule(func(value any) string)`, Rust
  `.rule(|value: &Value| -> Option<String>)`, returning the message or nothing. It runs on forms, imports, tools and
  action fields, only for a present, non-empty value. Several rules run in order; the first message wins.
- Demo: a location's timezone must be a timezone the platform knows: `The timezone field must be a valid
  timezone.` (Go `time.LoadLocation`, Rust `TimeZone::get`). This closes plan 7b's deferred minor.

## 3. The intermittent Rust failure

- Plan 10 saw `xlsx_import_keeps_the_leading_quote` fail to boot once. Time-boxed: run the suite repeatedly to catch
  the boot message; fix if found, otherwise record what was tried.
