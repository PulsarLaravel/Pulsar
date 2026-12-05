package media

import (
	"context"
	"slices"
	"strings"

	medialibrary "github.com/spatie/laravel-medialibrary-go"
	laravel "go.laravel.com"
	"go.laravel.com/model"
	"go.laravel.com/web"

	"panel.local/panel"
)

const (
	thumbName = "thumb"
	thumbSize = 160
	allMedia  = "*"
)

type profile struct{}

func (profile) Collections(medialibrary.Owner) []medialibrary.Collection {
	return nil
}

func (profile) Conversions(media medialibrary.Media) []medialibrary.Conversion {
	if !strings.HasPrefix(media.MIMEType, "image/") {
		return nil
	}
	queued := false

	return []medialibrary.Conversion{{Name: thumbName, Width: thumbSize, Height: thumbSize, Fit: "crop", Queued: &queued}}
}

func Configure(ownerTypes ...string) func(*medialibrary.Config) {
	return func(cfg *medialibrary.Config) {
		cfg.Disk = "local"
		for _, ownerType := range ownerTypes {
			cfg.Profiles[ownerType] = profile{}
		}
	}
}

func Image[M any](label, attribute string) panel.Field {
	return panel.Image(label, attribute, hooks[M](attribute))
}

func Images[M any](label, attribute string) panel.Field {
	return panel.Images(label, attribute, hooks[M](attribute))
}

func File[M any](label, attribute string) panel.Field {
	return panel.File(label, attribute, hooks[M](attribute))
}

func Observe[M any]() laravel.Listener {
	return laravel.ListenAtDispatch(func(ctx context.Context, event model.Deleted[M]) error {
		owner, err := medialibrary.OwnerOf(&event.Model)
		if err != nil {
			return err
		}

		return medialibrary.From(ctx).ClearMediaCollection(ctx, owner, allMedia)
	})
}

func hooks[M any](collection string) panel.MediaHooks[M] {
	return panel.MediaHooks[M]{
		Load: func(ctx context.Context, record M) ([]panel.MediaItem, error) {
			attached, err := attachedTo(ctx, &record, collection)
			if err != nil {
				return nil, err
			}
			items := make([]panel.MediaItem, 0, len(attached))
			for _, media := range attached {
				items = append(items, panel.MediaItem{
					ID:        media.ID,
					Name:      media.FileName,
					Size:      media.Size,
					MimeType:  media.MIMEType,
					Thumbnail: strings.HasPrefix(media.MIMEType, "image/"),
				})
			}

			return items, nil
		},
		Sync: func(ctx context.Context, record M, slots []panel.MediaSlot) error {
			return syncCollection(ctx, &record, collection, slots)
		},
		Open: func(ctx context.Context, _ M, id int64, conversion string) (*web.Response, error) {
			library := medialibrary.From(ctx)
			media, err := library.Find(ctx, id)
			if err != nil {
				return nil, err
			}

			return library.Download(ctx, media, conversion, true), nil
		},
	}
}

func attachedTo[M any](ctx context.Context, record *M, collection string) ([]medialibrary.Media, error) {
	owner, err := medialibrary.OwnerOf(record)
	if err != nil {
		return nil, err
	}

	return medialibrary.From(ctx).GetMedia(ctx, owner, collection)
}

func syncCollection[M any](ctx context.Context, record *M, collection string, slots []panel.MediaSlot) error {
	library := medialibrary.From(ctx)
	owner, err := medialibrary.OwnerOf(record)
	if err != nil {
		return err
	}
	current, err := library.GetMedia(ctx, owner, collection)
	if err != nil {
		return err
	}
	for _, media := range current {
		if slices.ContainsFunc(slots, func(slot panel.MediaSlot) bool { return slot.ID == media.ID }) {
			continue
		}
		if err := library.Delete(ctx, media.ID); err != nil {
			return err
		}
	}
	order := make([]int64, 0, len(slots))
	for _, slot := range slots {
		if slot.Upload == nil {
			order = append(order, slot.ID)
			continue
		}
		attached, err := library.AddMediaFromDisk(owner, slot.Upload.Key, slot.Upload.Disk).
			PreservingOriginal().
			UsingFileName(slot.Upload.Name).
			ToMediaCollection(ctx, collection)
		if err != nil {
			return err
		}
		order = append(order, attached.ID)
	}
	if len(order) == 0 {
		return nil
	}

	return library.SetOrder(ctx, owner, collection, order, 1)
}
