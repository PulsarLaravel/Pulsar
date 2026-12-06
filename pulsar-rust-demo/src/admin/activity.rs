use laravel::auth::Access;
use laravel::event::Dispatcher;
use panel::activity::{Activity, Subject, annotate, options, subject};
use spatie_activitylog::{ActivityDraft, ActivityModel, LogOptions, observe};

use super::{
    CompaniesResource, DriversResource, FleetPermissions, LocationsResource, ReservationsResource,
    UnavailabilitiesResource, UsersResource, VehiclesResource,
};
use crate::models::{Company, Driver, Location, Reservation, Unavailability, User, Vehicle};

pub struct FleetActivity;

impl Activity for FleetActivity {
    type User = User;
    type Users = UsersResource<FleetPermissions>;

    fn subjects() -> Vec<Subject<User>> {
        vec![
            subject::<VehiclesResource>(),
            subject::<CompaniesResource>(),
            subject::<DriversResource>(),
            subject::<LocationsResource>(),
            subject::<ReservationsResource>(),
            subject::<UnavailabilitiesResource>(),
            subject::<UsersResource<FleetPermissions>>(),
        ]
    }

    async fn allow(user: &User) -> laravel::Result<Access> {
        panel::permission::access::<FleetPermissions>(user, "view activity").await
    }
}

pub fn observe_fleet(events: &mut Dispatcher) {
    observe::<Vehicle>(events);
    observe::<Company>(events);
    observe::<Driver>(events);
    observe::<Location>(events);
    observe::<Reservation>(events);
    observe::<Unavailability>(events);
    observe::<User>(events);
}

fn mark(draft: &mut ActivityDraft) -> spatie_activitylog::Result<()> {
    annotate::<FleetActivity>(draft);

    Ok(())
}

impl ActivityModel for Vehicle {
    fn get_activitylog_options(&self) -> LogOptions {
        options::<VehiclesResource>()
    }

    fn before_activity_logged(&self, draft: &mut ActivityDraft, _event: &str) -> spatie_activitylog::Result<()> {
        mark(draft)
    }
}

impl ActivityModel for Company {
    fn get_activitylog_options(&self) -> LogOptions {
        options::<CompaniesResource>()
    }

    fn before_activity_logged(&self, draft: &mut ActivityDraft, _event: &str) -> spatie_activitylog::Result<()> {
        mark(draft)
    }
}

impl ActivityModel for Driver {
    fn get_activitylog_options(&self) -> LogOptions {
        options::<DriversResource>()
    }

    fn before_activity_logged(&self, draft: &mut ActivityDraft, _event: &str) -> spatie_activitylog::Result<()> {
        mark(draft)
    }
}

impl ActivityModel for Location {
    fn get_activitylog_options(&self) -> LogOptions {
        options::<LocationsResource>()
    }

    fn before_activity_logged(&self, draft: &mut ActivityDraft, _event: &str) -> spatie_activitylog::Result<()> {
        mark(draft)
    }
}

impl ActivityModel for Reservation {
    fn get_activitylog_options(&self) -> LogOptions {
        options::<ReservationsResource>()
    }

    fn before_activity_logged(&self, draft: &mut ActivityDraft, _event: &str) -> spatie_activitylog::Result<()> {
        mark(draft)
    }
}

impl ActivityModel for Unavailability {
    fn get_activitylog_options(&self) -> LogOptions {
        options::<UnavailabilitiesResource>()
    }

    fn before_activity_logged(&self, draft: &mut ActivityDraft, _event: &str) -> spatie_activitylog::Result<()> {
        mark(draft)
    }
}

impl ActivityModel for User {
    fn get_activitylog_options(&self) -> LogOptions {
        options::<UsersResource<FleetPermissions>>()
    }

    fn before_activity_logged(&self, draft: &mut ActivityDraft, _event: &str) -> spatie_activitylog::Result<()> {
        mark(draft)
    }
}
