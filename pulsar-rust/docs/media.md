# Media

Image, Images and File fields upload files to the panel and show them on the list, detail and form pages. The
`spatie-medialibrary` feature stores them with
[laravel-medialibrary](https://github.com/spatie/laravel-medialibrary-rust). It's optional: a panel without media fields
works as before.

## Install

```toml
panel = { version = "...", features = ["spatie-medialibrary"] }
spatie-laravel-medialibrary = "0.1.6"
```

Register the library's provider, which adds the `media` and `temporary_uploads` migrations. Then register the library
yourself, built from your configuration, so it knows each media field's collection:

```rust
use spatie_medialibrary::MediaLibrary;

Application::configure()
    .with_providers(|providers| {
        providers.add(spatie_medialibrary::service_provider());
        providers.add(panel);
    })
    .with_services(|services| {
        services.singleton(async |app| {
            let mut library = MediaLibrary::from_config(app.config());
            panel::media::private_disk(&mut library);
            panel::media::register::<CarsResource>(&mut library);
            panel::media::register::<CompaniesResource>(&mut library);

            Ok(library)
        });
    })
    .with_events(|events, _| {
        panel::media::listen::<Car>(events);
        panel::media::listen::<Company>(events);
    })
```

- `private_disk` keeps files on the private `local` disk instead of the library's default, `public`.
- `register::<R>` gives each Image and Images field of `R` a 160×160 `thumb`, made straight away rather than on a
  queue.
- `listen::<M>` deletes a record's files when the record is deleted.

## Fields

```rust
panel::media::image("Logo", "logo")
    .accept(["image/png", "image/jpeg"])
    .max_size(2 * 1024 * 1024),
panel::media::images("Photos", "photos").accept(["image/jpeg", "image/png"]),
panel::media::file("Registration", "registration").accept(["application/pdf"]),
```

- Each field is a media collection named by its attribute, under the model's morph name, such as `car`.
- `accept` lists the MIME types the field takes. The type comes from the file's bytes, not its name, so a PNG named
  `registration.pdf` is refused. Without `accept`, any type is allowed.
- `max_size` is in bytes. The default is 10 MiB.
- An Images field holds up to 10 files; `max_files(n)` changes that. Image and File hold one.
- Image shows on the list. Images and File are hidden there.

To store media some other way, build the fields with `Field::image`, `Field::images` or `Field::file` and your own
`MediaHooks::new(load, sync, open)`.

## How a save works

1. Choosing a file uploads it to `POST {path}/uploads/{resource}/{field}`. The panel checks the type and size, keeps the
   file on the upload disk under `panel-uploads/<user id>/...`, and answers with a token. A user who can't list the
   resource, or a field that isn't an editable media field, gets a `403`.
2. Saving the form sends the field as a list of `{"id": n}` for files it keeps and `{"upload": "<token>"}` for new
   ones, in the order shown.
3. The record and its media change in one transaction. A token belongs to the user, resource and field it was uploaded
   for, and expires after 24 hours; any other token, or a media id the record doesn't have, is
   `The selected {label} is invalid.` and nothing is saved. The upload stays, so the same token works on the next try.

Files are served from `{path}/resources/{resource}/{id}/media/{media}` and `.../{media}/thumb`, through the resource's
`scope` and `view` policy. A media id that doesn't belong to that record is a `404`.

Call `.upload_disk(name)` on the panel to stage uploads on a disk other than `local`.
