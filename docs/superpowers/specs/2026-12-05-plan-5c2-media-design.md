# Plan 5c-2: Image, Images and File fields

Second half of plan 5c (rich fields). 5c-1 shipped Markdown and Tags. This adds the media fields the main spec names,
backed by Spatie's Media Library ports: Go `github.com/spatie/laravel-medialibrary-go` v0.1.1, Rust
`spatie-laravel-medialibrary` 0.1.6.

## Intent

Admins attach a logo to a company, photos to a car and a registration document to a car. Nova has Image, Images and
File fields; the main spec says Media Library backs them, with thumbnails. A panel without the integration behaves
exactly as before.

## Goals

- **Three fields.** `Image` (one image, shown as a thumbnail on the list and detail page), `Images` (a gallery of
  images, detail page and form only) and `File` (one file of any accepted type, shown as a download link).
- **Upload first, save with the record.** Choosing a file uploads it at once to a panel endpoint, which stores it on a
  staging disk and answers with a token. The form keeps sending typed JSON: a media field's value is a list of items,
  each either `{"id": <media id>}` (kept) or `{"upload": "<token>"}` (new). Saving the record syncs the field's
  collection in the record's transaction: listed media stay in order, omitted media are deleted, uploads are attached.
  A 422 keeps already uploaded files, so the admin never chooses them twice.
- **Files are served by the panel.** `GET {panel}/resources/{key}/{id}/media/{media}` (and `/{media}/thumb`) streams
  the file after the resource's Scope and `view` policy pass, and only if the media belongs to that record and to one
  of its media fields. Media is stored on a private disk; there are no public URLs.
- **Integration.** Optional, like tags. Go package `panel.local/panel/media`, Rust feature `spatie-medialibrary`. The
  core knows media fields through hooks; the integration supplies them with the Spatie port. Each field is one
  collection on the model; Image and Images get a `thumb` conversion (crop 160 × 160) that runs synchronously, so no
  queue worker is needed.
- **Demo.** Company logo (Image), car photos (Images), car registration document (File, PDF only). The shared seed
  attaches a logo to Acme, one photo to car 1 and a registration to car 1, from fixture files in `docs/fleet-media/`.
- **Contract.** Components `image`, `images` and `file`. Descriptors carry `accept` (MIME types, empty means any) and
  `max_size` (bytes); `images` carries `max_files`. A media value is a list of
  `{id, name, size, mime_type, url, thumbnail_url}` (`thumbnail_url` null for files and non-images). The panel's
  shared props gain `upload_url`.

## Validation

All messages follow Laravel's wording:

- Upload endpoint (`POST {panel}/uploads`, multipart `file`, plus `resource` and `field`): the user must be allowed
  to create or update that resource, and the field must be a visible form field on it, or 403.
  - Missing file: `The file field is required.`
  - Type outside `accept`, judged from the file's bytes, not its name: `The file field must be a file of type: pdf.`
    (extensions listed).
  - Over `max_size`: `The file field must not be greater than 10240 kilobytes.`
- Saving a record:
  - An Image or File value with more than one item, or an Images value over `max_files`:
    `The {label} field must not have more than {n} items.`
  - A token that is unknown, expired, another user's, or uploaded for another field, or an `id` that isn't already in
    this record's collection: `The selected {label} is invalid.`
  - `.Required()`: `The {label} field is required.` when the list is empty.

## Non-goals

- Reordering photos by drag and drop (the order of the submitted list is kept, but the UI only appends and removes).
- Responsive images, custom properties, captions, image editing.
- Media on the activity log, in exports, or in conformance of thumbnail bytes.
- Queued conversions; S3 configuration (any configured disk works, the demo uses local).

## Anti-goals

- A file reachable by URL without the record's Scope and `view` policy.
- Trusting the client's file name or MIME type for the accept check.
- Attaching an upload that another user made, or that was made for another field.
- A failed record save leaving new media attached.

## Constraints

- Go and Rust payloads identical. Media ids, names, sizes and MIME types come from the same seed files. Thumbnail
  bytes differ by language (ImageMagick versus the `image` crate); only their URLs are in payloads.
- Staged uploads live under `panel-uploads/<user id>/<token>/` on the configured staging disk and expire after
  24 hours. The token is 32 random bytes, hex-encoded.
- Code uses the neutral `panel` name, no comments, guard clauses, no single-letter names (Go's `t` and `fake` aside).

## Approaches

1. **Upload first, JSON references on save** (picked). Keeps the typed JSON form, every existing validation path, and
   files across a 422. One staging design in the panel core, identical in both languages.
2. Submit the whole form as multipart, like Nova. Every number and list arrives as a string, breaking typed
   validation in both cores, and the admin chooses files again after any 422.
3. Use each port's own temporary uploads. Only the Rust port has them; Go would need its own, and the two would differ
   in session binding and payloads.

For serving, panel routes behind Scope and policy beat public disk URLs: a registration document is private.

## What's left to the builder

Component styling, the upload progress display, the staging disk's name and how each core stores the hooks.
