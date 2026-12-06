package feature_test

import (
	"context"
	"errors"
	"slices"
	"testing"

	laravel "go.laravel.com"
	"go.laravel.com/model"

	"app/bootstrap"
	"app/models"
	"app/tests"

	"panel.local/panel"
)

type ranAction struct {
	resource string
	action   string
	id       any
	inPanel  bool
}

func TestActionRanSeesEachRecordThatRan(t *testing.T) {
	var calls []ranAction
	options := bootstrap.Options()
	options.Packages = bootstrap.Packages(func(panelOptions *panel.Options) {
		panelOptions.ActionRan = func(ctx context.Context, resource, action string, id any) error {
			calls = append(calls, ranAction{resource: resource, action: action, id: id, inPanel: panel.InPanel(ctx)})

			return nil
		}
	})
	client := tests.NewWith(t, options).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	toastAfter(t, client.ActingAs(&admin), "/admin/resources/reservations", "/admin/resources/reservations/actions/cancel",
		map[string]any{"ids": []int64{13, 14, 9}})

	want := []ranAction{
		{resource: "reservations", action: "cancel", id: int64(13), inPanel: true},
		{resource: "reservations", action: "cancel", id: int64(14), inPanel: true},
	}
	if !slices.Equal(calls, want) {
		t.Fatalf("ActionRan calls = %v, want %v", calls, want)
	}
}

func TestActionRanErrorRollsTheActionBack(t *testing.T) {
	options := bootstrap.Options()
	options.Packages = bootstrap.Packages(func(panelOptions *panel.Options) {
		panelOptions.ActionRan = func(context.Context, string, string, any) error {
			return errors.New("audit store down")
		}
	})
	client := tests.NewWith(t, options).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")

	client.ActingAs(&admin).PostJSON("/admin/resources/reservations/actions/cancel", map[string]any{"ids": []int64{13}}).AssertStatus(500)

	if status := statusOf(t, client, 13); status == "cancelled" {
		t.Fatal("reservation 13 was cancelled although ActionRan failed")
	}
}

func TestPanelUpdateAndDeleteDispatchModelEvents(t *testing.T) {
	var events []string
	options := bootstrap.Options()
	options.Listeners = append(slices.Clone(options.Listeners),
		laravel.ListenAtDispatch(func(_ context.Context, _ model.Updated[models.Vehicle]) error {
			events = append(events, "updated")

			return nil
		}),
		laravel.ListenAtDispatch(func(_ context.Context, _ model.Deleted[models.Vehicle]) error {
			events = append(events, "deleted")

			return nil
		}),
	)
	client := tests.NewWith(t, options).Seed("fleet")
	admin := fleetUser(t, client.Context(), "admin@fleet.test")
	client.ActingAs(&admin).PostJSON("/admin/resources/vehicles", newVehicle("VOLVO000000000004", "NEW-0005", acmeLocation)).AssertRedirect("/admin/resources/vehicles/13")

	client.ActingAs(&admin).PutJSON("/admin/resources/vehicles/13", map[string]any{"mileage": 99001}).AssertRedirect("/admin/resources/vehicles/13")
	client.ActingAs(&admin).Delete("/admin/resources/vehicles/13").AssertRedirect("/admin/resources/vehicles")

	if !slices.Equal(events, []string{"updated", "deleted"}) {
		t.Fatalf("events = %v, want updated then deleted", events)
	}
}
