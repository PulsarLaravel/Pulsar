# Plan 7c: Assign driver Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Assign and remove a reservation's driver from the panel, and show the executive, driver and arrival on the reservation page.

**Architecture:** Demo-only. Each demo gains `fleet.AssignDriver` / `fleet::assign_driver` and a remove function inside a transaction, two actions on the reservations resource, and three fields.

**Tech Stack:** Go demo (`pulsar-go-demo`), Rust demo (`pulsar-rust-demo`), conformance.

**Spec:** `docs/superpowers/specs/2026-12-05-plan-7c-assign-driver-design.md`

## Global Constraints

- Messages verbatim: `That driver is based at another location.`, `That driver is not available for those dates.`, confirm `Remove the driver from this reservation?`.
- Action keys `assign-driver`, `remove-driver`; field `driver_id`; option values are id strings; groups are location names.
- Go and Rust payloads identical.

## Review Focus

1. **Re-assigning the same driver** must not collide with its own reservation.
2. **Team scope:** a driver outside the current team isn't an option and is refused as an invalid selection.
3. **Status:** neither action is offered or runs on a non-pending reservation.

---

### Task 1: Go demo

**Files:** `pulsar-go-demo/fleet/reservations.go`, `pulsar-go-demo/admin/reservations.go`, test `pulsar-go-demo/tests/feature/panel_assign_driver_test.go`.

- [ ] Write tests for the Proof list (seed: reservation 20 is pending at location 3 with no driver; driver 3 is at location 3 and free; driver 1 is at location 1; reservation 13 is pending at location 1 with driver 1, and driver 2 is busy on active reservation 9 over the same days).
- [ ] Watch them fail; implement; run `go test ./...` in pulsar-go-demo.
- [ ] Commit `feat(pulsar-go-demo): assign driver`.

### Task 2: Rust demo

Same files in `pulsar-rust-demo` (`src/fleet/reservations.rs`, `src/admin/reservations.rs`, `tests/panel_assign_driver.rs`). Commit `feat(pulsar-rust-demo): assign driver`.

### Task 3: Conformance

Scenarios `reservation-assign-driver` (reservation 20, driver "3") and `reservation-assign-driver-elsewhere` (driver "1"), both languages; the reservation detail capture changes. Commit `test(conformance): assign driver`.
