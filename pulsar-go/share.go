package panel

import (
	"maps"

	"go.laravel.com/inertia"
	"go.laravel.com/web"
)

func (p *Panel) share(r *web.Request) (inertia.Props, error) {
	user, err := p.presentUser(r)
	if err != nil {
		return nil, err
	}
	navigation, err := p.navigation(r)
	if err != nil {
		return nil, err
	}
	notifications, err := p.notificationsProp(r)
	if err != nil {
		return nil, err
	}
	extra := map[string]any{}
	if p.options.Share != nil {
		extra, err = p.options.Share(r)
		if err != nil {
			return nil, err
		}
	}

	return inertia.Props(mergeShared(map[string]any{
		"panel":         map[string]any{"name": p.options.Name, "path": p.options.Path, "tokens_url": p.tokensURL(), "ai_url": p.aiURL(), "live": p.liveConfig()},
		"auth":          map[string]any{"user": user},
		"navigation":    navigation,
		"team":          sharedTeams(r.Context()),
		"notifications": notifications,
	}, extra)), nil
}

func mergeShared(panel, app map[string]any) map[string]any {
	merged := maps.Clone(app)
	maps.Copy(merged, panel)

	return merged
}

func (p *Panel) presentUser(r *web.Request) (any, error) {
	if p.options.User == nil || !signedIn(r) {
		return nil, nil
	}

	return p.options.User(r)
}

func orNil(text string) any {
	if text == "" {
		return nil
	}

	return text
}

func (p *Panel) navigation(r *web.Request) ([]map[string]any, error) {
	items := []map[string]any{}
	if !signedIn(r) {
		return items, nil
	}
	for index, dashboard := range p.options.Dashboards {
		href := p.options.Path + "/dashboards/" + dashboard.Key
		if index == 0 {
			href = p.options.Path
		}
		items = append(items, map[string]any{
			"key":     "dashboard-" + dashboard.Key,
			"label":   dashboard.Label,
			"href":    href,
			"section": "dashboards",
			"group":   nil,
			"icon":    orNil(dashboard.Icon),
		})
	}
	for _, definition := range p.options.Resources {
		listed, err := definition.listed(r.Context())
		if err != nil {
			return nil, err
		}
		if !listed {
			continue
		}
		key := definition.ResourceKey()
		items = append(items, map[string]any{
			"key":     key,
			"label":   definition.navLabel(),
			"href":    p.options.Path + "/resources/" + key,
			"section": definition.navSection(),
			"group":   orNil(definition.navGroup()),
			"icon":    orNil(definition.navIcon()),
		})
	}

	return items, nil
}
