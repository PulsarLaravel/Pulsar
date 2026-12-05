# Tags

The `panel.local/panel/tags` package connects the Tags field to [laravel-tags](https://github.com/spatie/laravel-tags-go).
It's optional: a panel without it works as before.

## Install

Register laravel-tags with your packages. It creates the `tags` and `taggables` tables when you run `laravel migrate`.

```go
import spatietags "github.com/spatie/laravel-tags-go"

func Packages() []laravel.Package {
	return []laravel.Package{
		spatietags.New(),
		panel.New(configurePanel),
	}
}
```

## A Tags field

```go
import "panel.local/panel/tags"

Fields: []panel.Field{
	tags.Field[models.Car]("Features", "features", "features"),
},
Filters: []panel.Filter[models.Car, models.User]{
	tags.Filter[models.Car, models.User]("feature", "Feature", "features"),
},
```

- The last argument is the tag type. Each field keeps its own vocabulary: features and languages never mix.
- The form suggests every tag of that type and accepts new ones. Saving replaces the record's tags of that type in the
  record's transaction, so a failed save changes nothing.
- The filter lists the type's tags and keeps the records that have the chosen one, inside the resource's `Scope`. Its
  values are tag ids.
- The model needs an `int64` key. Tags are stored under the model's morph name, such as `car`.

Tag types are a vocabulary shared by every team: an admin of one company sees tag names another company created as
suggestions. Don't put private words in tags.
