package feature_test

import (
	"encoding/json"
	"net/url"
	"slices"
	"strings"
	"testing"

	"go.laravel.com/broadcast"
	"go.laravel.com/broadcasttest"
	"go.laravel.com/laraveltest"
	"go.laravel.com/model"
	"panel.local/panel"

	"app/admin"
	"app/bootstrap"
	"app/models"
	"app/tests"
)

var reverbEnv = map[string]string{
	"BROADCAST_CONNECTION": "reverb",
	"REVERB_APP_ID":        "pulsar",
	"REVERB_APP_KEY":       "pulsar-key",
	"REVERB_APP_SECRET":    "pulsar-secret",
	"REVERB_HOST":          "localhost",
	"REVERB_PORT":          "8080",
	"REVERB_SCHEME":        "http",
}

type livePage struct {
	Props     map[string]any `json:"props"`
	LiveProps map[string]struct {
		Listeners []struct {
			Channel struct {
				Name string `json:"name"`
				Type string `json:"type"`
			} `json:"channel"`
			Events []string `json:"events"`
		} `json:"listeners"`
	} `json:"liveProps"`
}

func liveClient(t *testing.T, change ...func(*panel.Options)) (*laraveltest.Client, *broadcasttest.Fake) {
	t.Helper()
	options := bootstrap.Options()
	options.Packages = bootstrap.Packages(change...)
	client := tests.NewWith(t, options, laraveltest.Env(reverbEnv))
	broadcasts := broadcasttest.New(client)

	return client.Seed("fleet"), broadcasts
}

func visitLivePage(t *testing.T, client *laraveltest.Client, path string) livePage {
	t.Helper()
	body := withInertia(client).Get(path).AssertOK().Body
	var page livePage
	if err := json.Unmarshal([]byte(body), &page); err != nil {
		t.Fatalf("%s is not a page object: %v\n%s", path, err, body)
	}

	return page
}

func assertLiveOn(t *testing.T, page livePage, prop, channel string) {
	t.Helper()
	live, found := page.LiveProps[prop]
	if !found || len(live.Listeners) != 1 {
		t.Fatalf("liveProps[%q] = %+v, want one listener", prop, page.LiveProps)
	}
	listener := live.Listeners[0]
	if listener.Channel.Name != channel || listener.Channel.Type != "private" || !slices.Equal(listener.Events, []string{"panel.changed"}) {
		t.Fatalf("liveProps[%q] = %+v, want private %s on panel.changed", prop, listener, channel)
	}
}

func TestIndexPropsAreLive(t *testing.T) {
	client, _ := liveClient(t)
	page := visitLivePage(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/vehicles")

	assertLiveOn(t, page, "rows", "panel.vehicles")
	assertLiveOn(t, page, "pagination", "panel.vehicles")
	if len(page.LiveProps) != 2 {
		t.Fatalf("liveProps = %v, want rows and pagination", page.LiveProps)
	}
}

func TestLensPropsAreLive(t *testing.T) {
	client, _ := liveClient(t)
	page := visitLivePage(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/reservations/lenses/overdue")

	assertLiveOn(t, page, "rows", "panel.reservations")
	assertLiveOn(t, page, "pagination", "panel.reservations")
}

func TestDetailRecordAndRelationsAreLive(t *testing.T) {
	client, _ := liveClient(t)
	page := visitLivePage(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/vehicles/1")

	assertLiveOn(t, page, "record", "panel.vehicles")
	assertLiveOn(t, page, "relations.unavailabilities", "panel.unavailabilities")
}

func TestDashboardMetricsAreLiveOnThePanelChannel(t *testing.T) {
	client, _ := liveClient(t)
	page := visitLivePage(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin")

	assertLiveOn(t, page, "metrics", "panel")
}

func TestSharedLiveConfig(t *testing.T) {
	client, _ := liveClient(t)
	page := visitLivePage(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/vehicles")

	live := page.Props["panel"].(map[string]any)["live"]
	want := map[string]any{"key": "pulsar-key", "host": "localhost", "port": float64(8080), "scheme": "http", "auth_endpoint": "/admin/broadcasting/auth"}
	got, ok := live.(map[string]any)
	if !ok || len(got) != len(want) {
		t.Fatalf("panel.live = %#v, want %v", live, want)
	}
	for key, value := range want {
		if got[key] != value {
			t.Fatalf("panel.live[%q] = %#v, want %#v", key, got[key], value)
		}
	}
}

func TestNoLivePropsWithoutReverb(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	page := visitLivePage(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/vehicles")

	if len(page.LiveProps) != 0 {
		t.Fatalf("liveProps = %v, want none without Reverb", page.LiveProps)
	}
	if live := page.Props["panel"].(map[string]any)["live"]; live != nil {
		t.Fatalf("panel.live = %#v, want null", live)
	}
}

func TestLiveFalseOnThePanelTurnsItOff(t *testing.T) {
	client, _ := liveClient(t, func(options *panel.Options) { options.Live(false) })
	page := visitLivePage(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/vehicles")

	if len(page.LiveProps) != 0 {
		t.Fatalf("liveProps = %v, want none", page.LiveProps)
	}
	if live := page.Props["panel"].(map[string]any)["live"]; live != nil {
		t.Fatalf("panel.live = %#v, want null", live)
	}
}

func TestAdminLiveEnvFalseTurnsItOff(t *testing.T) {
	options := bootstrap.Options()
	options.Packages = bootstrap.Packages()
	env := map[string]string{"ADMIN_LIVE": "false"}
	for key, value := range reverbEnv {
		env[key] = value
	}
	client := tests.NewWith(t, options, laraveltest.Env(env))
	broadcasts := broadcasttest.New(client)
	client.Seed("fleet")
	page := visitLivePage(t, actingAsFleetUser(t, client, "admin@fleet.test"), "/admin/resources/vehicles")

	if len(page.LiveProps) != 0 {
		t.Fatalf("liveProps = %v, want none", page.LiveProps)
	}
	if live := page.Props["panel"].(map[string]any)["live"]; live != nil {
		t.Fatalf("panel.live = %#v, want null", live)
	}
	if changed := broadcasts.Named("panel.changed"); len(changed) != 0 {
		t.Fatalf("panel.changed = %d broadcasts, want none", len(changed))
	}
}

func TestLiveFalseOnAResourceTurnsItOff(t *testing.T) {
	client, _ := liveClient(t, func(options *panel.Options) {
		for index, definition := range options.Resources {
			if definition.ResourceKey() == "vehicles" {
				options.Resources[index] = admin.Vehicles.Live(false)
			}
		}
	})
	signedIn := actingAsFleetUser(t, client, "admin@fleet.test")

	if page := visitLivePage(t, signedIn, "/admin/resources/vehicles"); len(page.LiveProps) != 0 {
		t.Fatalf("vehicles liveProps = %v, want none", page.LiveProps)
	}
	assertLiveOn(t, visitLivePage(t, signedIn, "/admin/resources/drivers"), "rows", "panel.drivers")
}

func TestSavingARecordBroadcastsAChange(t *testing.T) {
	client, broadcasts := liveClient(t)
	before := len(broadcasts.Named("panel.changed"))
	renameLocation(t, client)

	changed := broadcasts.Named("panel.changed")[before:]
	channels := []broadcast.Channel{}
	for _, sent := range changed {
		channels = append(channels, sent.Channels...)
		if len(sent.Payload()) != 0 {
			t.Fatalf("payload = %v, want {}", sent.Payload())
		}
	}
	if !slices.Contains(channels, broadcast.Private("panel.locations")) || !slices.Contains(channels, broadcast.Private("panel")) {
		t.Fatalf("panel.changed went to %v, want private panel.locations and panel", channels)
	}
}

func TestNoBroadcastsWithoutReverb(t *testing.T) {
	client := tests.New(t).Seed("fleet")
	broadcasts := broadcasttest.New(client)
	renameLocation(t, client)

	if changed := broadcasts.Named("panel.changed"); len(changed) != 0 {
		t.Fatalf("panel.changed = %v, want nothing without Reverb", changed)
	}
}

func renameLocation(t *testing.T, client *laraveltest.Client) {
	t.Helper()
	location, err := model.Find[models.Location](client.Context(), 1)
	if err != nil {
		t.Fatal(err)
	}
	location.Name = "Renamed Depot"
	if err := model.Save(client.Context(), &location); err != nil {
		t.Fatal(err)
	}
}

func authorizeChannel(client *laraveltest.Client, channel string) int {
	return client.Post("/admin/broadcasting/auth", url.Values{"socket_id": {"1234.5678"}, "channel_name": {channel}}).Status
}

func TestChannelAuthAllowsViewers(t *testing.T) {
	client, _ := liveClient(t)
	signedIn := actingAsFleetUser(t, client, "coordinator@acme.test")

	for _, channel := range []string{"private-panel", "private-panel.vehicles"} {
		if status := authorizeChannel(signedIn, channel); status != 200 {
			t.Fatalf("%s = %d, want 200", channel, status)
		}
	}
}

func TestChannelAuthRefusesUsersWithoutViewAny(t *testing.T) {
	client, _ := liveClient(t)
	signedIn := actingAsFleetUser(t, client, "robert@acme.test")
	if status := withInertia(signedIn).Get("/admin/resources/roles").Status; status != 403 {
		t.Fatalf("roles index = %d, want robert kept out", status)
	}

	for _, channel := range []string{"private-panel.roles", "private-panel.missing", "private-elsewhere"} {
		if status := authorizeChannel(signedIn, channel); status != 403 {
			t.Fatalf("%s = %d, want 403", channel, status)
		}
	}
}

func TestChannelAuthNeedsASignedInUser(t *testing.T) {
	client, _ := liveClient(t)

	response := client.Post("/admin/broadcasting/auth", url.Values{"socket_id": {"1234.5678"}, "channel_name": {"private-panel"}})
	if strings.Contains(response.Body, "pulsar-key:") {
		t.Fatalf("guest channel auth = %d %s, want a refusal", response.Status, response.Body)
	}
}
