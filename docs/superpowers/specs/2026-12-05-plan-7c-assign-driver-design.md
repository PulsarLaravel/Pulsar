# Plan 7c: Assign driver and the full reservation page

The main spec's demo lists five actions; four exist. Plan 4c deferred **Assign driver** because it needs the driver
availability rule, which 4c's successors built. The reservation page also leaves out three of the spec's reservation
fields: the executive, the optional driver and the arrival time. 7c adds the action and shows those fields. It is demo
work only: the panel already has what it needs (select options with groups, action rules, nullable belongs-to
display).

## Decisions

- 2026-12-05: the user said "keep going"; the calls below are mine, in the same dive-in mode as plans 5–7b.

## The reservation page

- New fields, both languages, in this order after Car: **Executive** (belongs-to users, `user_id`), **Driver**
  (belongs-to drivers, `driver_id`; a reservation without one shows "—"). After Flight number: **Arrival**
  (datetime, `arrival_at`, hidden on the list).
- Reservations stay read-only outside actions (no create or update policy), so none of these reach a form.

## Assign driver

- Action key `assign-driver`, label "Assign driver", one reservation at a time, on **pending** reservations only.
- One field: a required select "Driver" (`driver_id`). Options are the drivers the admin can see in the current team
  (all drivers in "All companies"), labelled by name, grouped by location name, ordered by location then name. Values
  are driver ids as strings.
- Rules, checked in a transaction, errors on `driver_id`:
  - the driver is at the car's location: otherwise `That driver is based at another location.`
  - the driver is free for the reservation's dates, ignoring this reservation: otherwise
    `That driver is not available for those dates.`
  - (same company follows from the location.)
- Assigning replaces any driver already set. Activity is logged as for any action.

## Remove driver

- Action key `remove-driver`, label "Remove driver", one at a time, on pending reservations that have a driver;
  destructive, with confirm `Remove the driver from this reservation?`. Sets `driver_id` to null.

## Tools

Both actions become tools (`reservations_assign_driver`, `reservations_remove_driver`) through 6a's registry with no
extra code; the AI panel asks for confirmation as for any write.

## Non-goals

- Narrowing the options to the reservation's location. Options don't know the record; the location rule refuses a
  wrong pick with a clear message.

## Proof

- Demo tests in both languages: assign a free driver at the location; refuse another location's driver; refuse a busy
  driver; re-assigning the same driver succeeds (its own reservation is ignored); not offered on an active
  reservation; options follow the team; remove driver; the detail page shows executive, driver and arrival.
- Conformance: the reservation detail capture carries the new fields and actions; scenarios for a successful and a
  refused assignment.
