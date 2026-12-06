# Media

Image, Images and File fields upload files to the panel and show them on the list, detail and form pages. The
`panel.local/panel/media` package stores them with [laravel-medialibrary](https://github.com/spatie/laravel-medialibrary-go).
It's optional: a panel without media fields works as before.

## Install

Register the media library with your packages and give it the owner types that have media fields. It creates the
`media` table when you run `laravel migrate`.

```go
import (
	medialibrary "github.com/spatie/laravel-medialibrary-go"

	"panel.local/panel/media"
)

func Packages() []laravel.Package {
	return []laravel.Package{
		medialibrary.New(media.Configure("company", "car")),
		panel.New(configurePanel),
	}
}
```

`Configure` keeps files on the private `local` disk and makes a 160×160 `thumb` of every image, straight away rather
than on a queue. Add a listener for each model with media, so deleting a record deletes its files:

```go
Listeners: []laravel.Listener{
	media.Observe[models.Car](),
	media.Observe[models.Company](),
},
```

## Fields

```go
Fields: []panel.Field{
	media.Image[models.Company]("Logo", "logo").Accept("image/png", "image/jpeg").MaxSize(2 * 1024 * 1024),
	media.Images[models.Car]("Photos", "photos").Accept("image/jpeg", "image/png"),
	media.File[models.Car]("Registration", "registration").Accept("application/pdf"),
},
```

- Each field is a media collection named by its attribute.
- `Accept` lists the MIME types the field takes. The type comes from the file's bytes, not its name, so a PNG named
  `registration.pdf` is refused. Without `Accept`, any type is allowed.
- `MaxSize` is in bytes. The default is 10 MiB.
- An Images field holds up to 10 files; `MaxFiles(n)` changes that. Image and File hold one.
- Image shows on the list. Images and File are hidden there.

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
`Scope` and `view` policy. A media id that doesn't belong to that record is a `404`.

Set `Options.UploadDisk` to stage uploads on a disk other than `local`.

## Files on actions

An action can take files, such as photos at check-in. List the same media field on the resource and on the action:

```go
func damagePhotos() panel.Field {
	return media.Images[models.Reservation]("Damage photos", "damage_photos").Accept("image/jpeg", "image/png").MaxFiles(10)
}

Fields: []panel.Field{damagePhotos().HideFromIndex()},
Actions: []panel.Action[models.Reservation, models.User]{{
	Key:    "check-in",
	Label:  "Check in",
	Fields: []panel.Field{panel.Number("Odometer", "odometer").Required(), damagePhotos()},
	Run:    checkIn,
}},
```

- The resource field shows and serves the files; the action field adds to the same collection.
- The dialog uploads each file at once to `{path}/uploads/{resource}/actions/{action}/{field}`. That needs the list's
  `ViewAny` and the action's permission; the checks and messages are the same as a form upload.
- After `Run` succeeds, the uploads are **appended** to the record's collection in the same transaction. Files
  already there stay. If the run fails, nothing is attached and the uploads stay staged, so the admin can submit again.
- `Run` doesn't receive the files. A value may only hold new uploads (`{"upload": token}`).
- Boot fails if the action is `Bulk` or the resource has no media field with that attribute.
- Tools leave media fields out, so the action's tool runs without files.
