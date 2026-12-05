# Plan 7b: URL field, calendar links and opening hours

The main spec's demo uses Opening Hours (a location's hours; a pickup must fall within them) and Calendar Links ("Add
to calendar" on a reservation). The pickup rule exists, but no page shows a location's hours, and nothing offers
calendar links. Showing links needs a field the panel lacks: Nova's URL field. 7b adds it to the panel and gives it
three real uses in the demo.

## Decisions

- 2026-12-05: the user said "keep going"; the calls below are mine, in the same dive-in mode as plans 5–7a.
- Ports: Go `github.com/spatie/calendar-links-go` v0.1.0 and `github.com/spatie/opening-hours-go` v0.1.0 (already in
  the demo); Rust `spatie-calendar-links` 1.0.1 and `spatie-opening-hours` 1.0.3 (already in the demo).

## The URL field (panel)

- Go `panel.URL(label, attribute)`, Rust `Field::url(label, column)` and `Field::url_input(label, name)`; component
  `url`.
- `.LinkText("...")` / `.link_text("...")` shows that text instead of the address; the descriptor carries
  `link_text` (string or null).
- List and detail pages show a link opening in a new tab; a null or empty value shows "—".
- The form uses a URL input. A value must be an absolute `http` or `https` address: otherwise
  `The :attribute field must be a valid URL.` `Max` limits its length as for text.
- Computed URL fields (Go `panel.Computed`, Rust `.computed`) work like any computed field.
- In tool schemas (6a): `{type: "string", format: "uri"}`.

## Demo

- **Company website** becomes a URL field (it holds addresses already).
- **Location detail** gains a computed text field "Opening hours", built with the library's consecutive-days grouping:
  `Mon–Fri 08:00-20:00; Sat 09:00-13:00; Sun closed`. Days are three-letter English names, a run of days is joined
  with an en dash, several ranges on a day with `, `, and a closed run reads `closed`. Hidden on the list.
- **Reservation detail** gains two computed URL fields, "Google Calendar" and "Outlook", with link text
  "Add to Google Calendar" and "Add to Outlook". The event is titled `Reservation: {car title}`, runs from `starts_at`
  to `ends_at` in the location's timezone, and its address is the location's name, address and city. Hidden on the
  list and form.
- ICS files aren't offered: they stamp the current time, which would make the two languages' pages differ.

## Proof

- Field tests in both cores (descriptor, display value, validation messages, tool schema).
- Demo tests: a company's website saves and rejects `ftp://` and `example`; a location's hours summary; a
  reservation's calendar links.
- Conformance: the company, location and reservation detail captures now carry the new values and must match.
- UI tests: link rendering (with and without link text, empty value), the form input.
