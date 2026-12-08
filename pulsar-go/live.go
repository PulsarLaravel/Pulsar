package panel

import (
	"context"
	"strconv"
	"strings"

	laravel "go.laravel.com"
	"go.laravel.com/auth"
	"go.laravel.com/broadcast"
	"go.laravel.com/inertia"
	"go.laravel.com/model"
	"go.laravel.com/routing"
	"go.laravel.com/web"
)

const liveEvent = "panel.changed"

const liveChannel = "panel"

type liveChange struct {
	channel broadcast.Channel
}

func (change liveChange) BroadcastOn() []broadcast.Channel {
	return []broadcast.Channel{change.channel}
}

func (liveChange) BroadcastAs() string {
	return liveEvent
}

func (options *Options) Live(on bool) {
	options.static = !on
}

func (res Resource[M, U]) Live(on bool) Resource[M, U] {
	res.static = !on

	return res
}

func (res Resource[M, U]) isLive() bool {
	return !res.static
}

func (dashboard Dashboard) Live(on bool) Dashboard {
	dashboard.static = !on

	return dashboard
}

func (res Resource[M, U]) changeListeners(changed func(ctx context.Context, key string) error) []laravel.Listener {
	key := res.Key

	return []laravel.Listener{
		laravel.Listen(func(ctx context.Context, _ model.Created[M]) error { return changed(ctx, key) }),
		laravel.Listen(func(ctx context.Context, _ model.Updated[M]) error { return changed(ctx, key) }),
		laravel.Listen(func(ctx context.Context, _ model.Deleted[M]) error { return changed(ctx, key) }),
	}
}

func (p *Panel) liveOn() bool {
	if p.options.static || p.options.Env == nil || !p.options.Env.Bool("ADMIN_LIVE", true) {
		return false
	}

	return p.options.Env.String("BROADCAST_CONNECTION", "") == "reverb" && p.options.Env.String("REVERB_APP_KEY", "") != ""
}

func (p *Panel) liveConfig() any {
	if !p.liveOn() {
		return nil
	}
	env := p.options.Env
	port, err := strconv.Atoi(env.String("REVERB_PORT", "8080"))
	if err != nil {
		port = 8080
	}
	scheme := "http"
	if strings.EqualFold(env.String("REVERB_SCHEME", "http"), "https") {
		scheme = "https"
	}

	return map[string]any{
		"key":           env.String("REVERB_APP_KEY", ""),
		"host":          env.String("REVERB_HOST", "localhost"),
		"port":          port,
		"scheme":        scheme,
		"auth_endpoint": p.options.Path + "/broadcasting/auth",
	}
}

func (p *Panel) resourceLive(definition ResourceDefinition) bool {
	return p.liveOn() && definition.isLive()
}

func markLive(props map[string]any, channel string, keys ...string) {
	change := liveChange{channel: broadcast.Private(channel)}
	for _, key := range keys {
		value, found := props[key]
		if !found {
			continue
		}
		if prop, isProp := value.(*inertia.Prop); isProp {
			props[key] = prop.Live(change)
			continue
		}
		props[key] = inertia.Live(value, change)
	}
}

func resourceChannel(key string) string {
	return liveChannel + "." + key
}

func (p *Panel) markRelationsLive(definition ResourceDefinition, props map[string]any) {
	for _, field := range definition.fieldList() {
		key := "relations." + field.attribute
		if _, found := props[key]; !found {
			continue
		}
		target, found := p.registry[field.related]
		if !found || !p.resourceLive(target) {
			continue
		}
		markLive(props, resourceChannel(target.ResourceKey()), key)
	}
}

func (p *Panel) liveListeners() []laravel.Listener {
	if !p.liveOn() {
		return nil
	}
	listeners := []laravel.Listener{}
	for _, definition := range p.options.Resources {
		if !definition.isLive() {
			continue
		}
		listeners = append(listeners, definition.changeListeners(broadcastChange)...)
	}

	return listeners
}

func broadcastChange(ctx context.Context, key string) error {
	for _, channel := range []string{resourceChannel(key), liveChannel} {
		if err := broadcast.Send(ctx, broadcast.Private(channel), liveEvent, map[string]any{}); err != nil {
			laravel.Report(ctx, err)
		}
	}

	return nil
}

func (p *Panel) liveChannels() *routing.Channels {
	channels := &routing.Channels{}
	channels.PrivateRequest(liveChannel, func(*web.Request) (bool, error) {
		return true, nil
	})
	channels.PrivateRequest(liveChannel+".{key}", func(r *web.Request) (bool, error) {
		definition, found := p.registry[r.PathValue("key")]
		if !found || !p.resourceLive(definition) {
			return false, nil
		}

		return definition.listed(r.Context())
	})
	channels.PrivateRequest(liveChannel+".notifications.{user}", func(r *web.Request) (bool, error) {
		return p.notificationsOn() && signedIn(r) && r.PathValue("user") == auth.ID(r.Context()), nil
	})

	return channels
}
