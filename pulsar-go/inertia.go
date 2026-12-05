package panel

import (
	"crypto/sha256"
	"encoding/hex"
	"io/fs"
	"sync"

	"go.laravel.com/inertia"
	"go.laravel.com/web"
)

type panelInertia struct {
	panel *Panel
}

func (middleware panelInertia) Handle(r *web.Request, next web.Next) *web.Response {
	r, err := middleware.panel.withPanelContext(r)
	if err != nil {
		return web.Fail(err)
	}

	return inertia.Middleware{
		RootView: Namespace + "::app",
		Version:  func(*web.Request) string { return AssetVersion() },
		Share:    middleware.panel.share,
	}.Handle(r, next)
}

func (p *Panel) Render(r *web.Request, component string, props map[string]any) *web.Response {
	return inertia.Render(component, inertia.Props(props))
}

var AssetVersion = sync.OnceValue(func() string {
	digest := sha256.New()
	err := fs.WalkDir(dist, "dist", func(path string, entry fs.DirEntry, err error) error {
		if err != nil || entry.IsDir() {
			return err
		}
		contents, err := fs.ReadFile(dist, path)
		if err != nil {
			return err
		}
		digest.Write([]byte(path))
		digest.Write(contents)

		return nil
	})
	if err != nil {
		panic(err)
	}

	return hex.EncodeToString(digest.Sum(nil))[:16]
})
