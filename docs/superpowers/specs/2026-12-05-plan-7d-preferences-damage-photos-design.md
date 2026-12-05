# Plan 7d: Executive preferences and damage photos

Two reservation-era fields from the main spec are still missing: an executive's **preferences** (Markdown) and the
**damage report photos** taken at check-in. Preferences is a column and a field. Damage photos need one panel feature:
an action can take files. Check-in is an action, and actions don't accept uploads yet.

## Decisions

- 2026-12-05: the user said "keep going"; the calls below are mine, in the same dive-in mode as plans 5–7c.

## Media fields on actions (panel, both languages)

- An action may list an Image, Images or File field. Its attribute must match a media field of the same resource;
  that resource field shows the files and serves them (5c-2's media route), and the action field uses its
  collection. Otherwise boot fails: Go `panel: action %q on %q has media field %q that isn't a media field of the
  resource`, Rust the same text in a panic. Bulk actions can't have media fields (boot fails:
  `panel: bulk action %q on %q can't have media field %q`).
- **Upload:** `POST {panel}/uploads/{key}/actions/{action}/{field}`, multipart `file`, the same checks and messages
  as 5c-2's upload endpoint. Allowed when the admin may list the resource and the action's permission gate passes,
  and the field is a media field of that action; otherwise 403. Descriptors of action media fields carry this URL as
  `upload_url`.
- **Value:** a list of `{"upload": "<token>"}` items; an `{"id": …}` item, an unknown, expired or another field's
  token is `The selected {label} is invalid.`; more than `max_files` is the usual max message; `.Required()` as usual.
- **Running:** in the action's transaction, after `Run` succeeds, the uploads are **appended** to the record's
  collection (existing files stay, in order). If the run fails, nothing is attached and the staged files stay, so the
  admin can try again without choosing them twice. After a successful run the staged files are deleted.
- **Input:** the action's `Run` doesn't see media values; `Input` is unchanged.
- **Tools:** media fields stay out of tool input schemas (as for resources), so a tool run attaches nothing.
- **UI:** none. The action dialog already renders form components by descriptor, and the media form uploads to
  `upload_url` and submits references.

## Demo

- **Reservation:** new Images field "Damage photos" (`damage_photos`, JPEG or PNG, up to 10), hidden on the list. The
  Check in action gains an optional "Damage photos" field on the same collection.
- **User (executive):** new `preferences` column (text, default empty) and a Markdown field "Preferences", hidden on
  the list. Both demos migrate; the seed leaves it empty.

## Non-goals

- Removing photos from an action (append only); photos on bulk actions; photos through tools.

## Proof

- Demo tests in both languages: upload through the action endpoint (403 without the gate or for a non-media field,
  type check), check in with photos attaches them and shows them on the reservation, a failed check-in keeps the
  staged files and attaches nothing, an `id` item is invalid, the boot errors, and preferences save and render.
- Conformance: reservation detail (now with `damage_photos`) and user detail captures; the check-in action's
  descriptor carries its `upload_url`.
