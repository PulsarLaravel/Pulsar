package media_test

import (
	"testing"

	medialibrary "github.com/spatie/laravel-medialibrary-go"

	"panel.local/panel/media"
)

func TestConfigureStoresPrivatelyAndThumbnailsImagesInline(t *testing.T) {
	cfg := medialibrary.DefaultConfig()

	media.Configure("company", "car")(&cfg)

	if cfg.Disk != "local" {
		t.Fatalf("disk = %q, want the private local disk", cfg.Disk)
	}
	for _, owner := range []string{"company", "car"} {
		profile, ok := cfg.Profiles[owner]
		if !ok {
			t.Fatalf("no profile for %s", owner)
		}
		conversions := profile.Conversions(medialibrary.Media{MIMEType: "image/png"})
		if len(conversions) != 1 {
			t.Fatalf("%s image conversions = %+v", owner, conversions)
		}
		thumb := conversions[0]
		if thumb.Name != "thumb" || thumb.Width != 160 || thumb.Height != 160 || thumb.Fit != "crop" || thumb.Queued == nil || *thumb.Queued {
			t.Fatalf("thumb = %+v", thumb)
		}
		if documents := profile.Conversions(medialibrary.Media{MIMEType: "application/pdf"}); len(documents) != 0 {
			t.Fatalf("%s pdf conversions = %+v", owner, documents)
		}
	}
}
