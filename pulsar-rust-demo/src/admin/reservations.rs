use std::future::Future;
use std::pin::Pin;

use laravel::auth::Access;
use laravel::db::{Builder, col};
use laravel::time::tz::TimeZone;
use laravel::time::{Dates, ToSpan};
use panel::{Action, ActionInput, Field, Lens, Order, Resource, SelectOption};
use serde_json::{Value, json};
use spatie_calendar_links::Link;

use super::locations::company_location_ids;
use super::users::UsersResource;
use super::{DriversResource, VehiclesResource};
use crate::fleet;
use crate::models::{Driver, Location, Reservation, User, Vehicle};
use crate::policies::ReservationPolicy;

pub struct ReservationsResource;

impl Resource for ReservationsResource {
    type Model = Reservation;
    type User = User;

    const KEY: &'static str = "reservations";
    const LABEL: &'static str = "Reservations";
    const GROUP: Option<&'static str> = Some("Fleet");
    const ICON: Option<&'static str> = Some("calendar-check");
    const NAME: &'static str = "Reservation";

    fn fields() -> Vec<Field<Reservation, User>> {
        vec![
            Field::belongs_to::<VehiclesResource>("Vehicle", Reservation::vehicle_id).parent(),
            Field::belongs_to::<UsersResource>("Executive", Reservation::user_id),
            Field::belongs_to::<DriversResource>("Driver", Reservation::driver_id),
            Field::datetime("Starts", Reservation::starts_at),
            Field::datetime("Ends", Reservation::ends_at),
            Field::badge("Status", Reservation::status)
                .map([
                    ("pending", "info"),
                    ("active", "success"),
                    ("completed", "neutral"),
                    ("cancelled", "danger"),
                ])
                .filterable(),
            Field::text("Flight number", Reservation::flight_number),
            Field::datetime("Arrival", Reservation::arrival_at).hide_from_index(),
            damage_photos_field().hide_from_index(),
            Field::url_input("Google Calendar", "google_calendar")
                .link_text("Add to Google Calendar")
                .hide_from_index()
                .computed_with(|_, reservation: Reservation| calendar_link(reservation, Link::google)),
            Field::url_input("Outlook", "outlook")
                .link_text("Add to Outlook")
                .hide_from_index()
                .computed_with(|_, reservation: Reservation| calendar_link(reservation, Link::web_outlook)),
            panel::activity::field::<super::FleetActivity, Reservation>(),
        ]
    }

    fn lenses() -> Vec<Lens<Reservation, User>> {
        vec![
            Lens::new("overdue", "Overdue returns", overdue_returns)
                .order_by(vec![Order::asc(Reservation::ends_at)]),
            Lens::new("airport-pickups", "Upcoming airport pickups", airport_pickups)
                .order_by(vec![Order::asc(Reservation::starts_at)]),
        ]
    }

    fn actions() -> Vec<Action<Reservation, User>> {
        vec![
            Action::new("check-out", "Check out", check_out)
                .fields(vec![
                    odometer_field(),
                    fuel_field(),
                    Field::text_input("Notes", "notes").max(500),
                ])
                .can(in_status("pending")),
            Action::new("check-in", "Check in", check_in)
                .fields(vec![
                    odometer_field(),
                    fuel_field(),
                    Field::text_input("Notes", "notes").max(500),
                    Field::text_input("Damage", "damage").max(2000),
                    damage_photos_field(),
                ])
                .can(in_status("active")),
            Action::new("cancel", "Cancel", cancel)
                .bulk()
                .destructive()
                .confirm("Cancel the selected reservations?")
                .can(in_status("pending")),
            Action::new("assign-driver", "Assign driver", assign_driver)
                .fields(vec![
                    Field::select_input("Driver", "driver_id", driver_options).required(),
                ])
                .can(in_status("pending")),
            Action::new("remove-driver", "Remove driver", remove_driver)
                .destructive()
                .confirm("Remove the driver from this reservation?")
                .can(|_user, reservation| reservation.status == "pending" && reservation.driver_id.is_some()),
        ]
    }

    fn query() -> Builder<Reservation> {
        Reservation::query()
    }

    fn record_id(reservation: &Reservation) -> u64 {
        reservation.id
    }

    fn title(reservation: &Reservation) -> String {
        format!("Reservation #{}", reservation.id)
    }

    async fn scope(_user: &User, query: Builder<Reservation>) -> laravel::Result<Builder<Reservation>> {
        let Some(locations) = company_location_ids().await? else {
            return Ok(query);
        };
        let vehicles: Vec<u64> = Vehicle::query()
            .filter(Vehicle::location_id.is_in(locations))
            .get()
            .await?
            .iter()
            .map(|vehicle| vehicle.id)
            .collect();

        Ok(query.filter(Reservation::vehicle_id.is_in(vehicles)))
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        ReservationPolicy::view_any(user).await
    }

    async fn create(_user: &User) -> laravel::Result<Access> {
        Ok(Access::deny("Reservations change through their actions."))
    }

    async fn view(user: &User, reservation: &Reservation) -> laravel::Result<Access> {
        ReservationPolicy::view(user, reservation).await
    }

    async fn update(_user: &User, _reservation: &Reservation) -> laravel::Result<Access> {
        Ok(Access::deny("Reservations change through their actions."))
    }

    async fn delete(_user: &User, _reservation: &Reservation) -> laravel::Result<Access> {
        Ok(Access::deny("Reservations change through their actions."))
    }
}

fn overdue_returns(_user: &User, query: Builder<Reservation>) -> Builder<Reservation> {
    query
        .filter(Reservation::status.eq("active"))
        .filter(Reservation::ends_at.lt(laravel::now().timestamp()))
}

fn airport_pickups(_user: &User, query: Builder<Reservation>) -> Builder<Reservation> {
    let now = laravel::now().timestamp();

    query
        .filter(Reservation::status.eq("pending"))
        .filter(Reservation::flight_number.is_not_null())
        .filter(col("flight_number").ne(""))
        .filter(Reservation::starts_at.ge(now))
        .filter(Reservation::starts_at.le(now.plus(48.hours())))
}

fn damage_photos_field() -> Field<Reservation, User> {
    panel::media::images("Damage photos", "damage_photos")
        .accept(["image/jpeg", "image/png"])
        .max_files(10)
}

fn odometer_field() -> Field<Reservation, User> {
    Field::number_input("Odometer", "odometer")
        .required()
        .min(0)
        .suffix("mi")
}

fn fuel_field() -> Field<Reservation, User> {
    Field::number_input("Fuel", "fuel")
        .required()
        .min(0)
        .max(100)
        .suffix("%")
}

fn in_status(status: &'static str) -> impl Fn(&User, &Reservation) -> bool + Send + Sync + 'static {
    move |_user, reservation| reservation.status == status
}

async fn check_out(_user: User, reservation: Reservation, input: ActionInput) -> laravel::Result<()> {
    fleet::check_out(
        reservation.id,
        input.int("odometer"),
        input.int("fuel"),
        input.text("notes"),
    )
    .await
}

async fn check_in(_user: User, reservation: Reservation, input: ActionInput) -> laravel::Result<()> {
    fleet::check_in(
        reservation.id,
        input.int("odometer"),
        input.int("fuel"),
        input.text("notes"),
        input.text("damage"),
    )
    .await
}

async fn cancel(_user: User, reservation: Reservation, _input: ActionInput) -> laravel::Result<()> {
    fleet::cancel(reservation.id).await
}

fn driver_options(_user: &User) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<SelectOption>>> + Send + '_>> {
    Box::pin(async {
        let mut locations = Location::query().order_by(Location::name.asc());
        if let Some(company_id) = crate::policies::team_company() {
            locations = locations.filter(Location::company_id.eq(company_id));
        }
        let mut options = Vec::new();
        for location in locations.get().await? {
            let drivers = Driver::query()
                .filter(Driver::location_id.eq(location.id))
                .order_by(Driver::name.asc())
                .get()
                .await?;
            for driver in drivers {
                options.push(SelectOption::new(json!(driver.id.to_string()), driver.name).group(location.name.clone()));
            }
        }

        Ok(options)
    })
}

async fn assign_driver(_user: User, reservation: Reservation, input: ActionInput) -> laravel::Result<()> {
    let driver_id = input
        .text("driver_id")
        .parse()
        .map_err(|_| laravel::validation::InvalidInput::new().with("driver_id", "That driver does not exist."))?;

    fleet::assign_driver(reservation.id, driver_id).await
}

async fn remove_driver(_user: User, reservation: Reservation, _input: ActionInput) -> laravel::Result<()> {
    fleet::remove_driver(reservation.id).await
}

async fn calendar_link(reservation: Reservation, render: fn(&Link) -> String) -> laravel::Result<Value> {
    let vehicle = Vehicle::find_or_fail(reservation.vehicle_id).await?;
    let location = Location::find_or_fail(vehicle.location_id).await?;
    let Ok(zone) = TimeZone::get(&location.timezone) else {
        return Ok(Value::Null);
    };
    let from = reservation.starts_at.to_zoned_datetime(zone.clone());
    let to = reservation.ends_at.to_zoned_datetime(zone);
    let title = format!("Reservation: {}", VehiclesResource::title(&vehicle));
    let link = Link::create(title, from, to)
        .map_err(|error| laravel::Error::msg(error.to_string()))?
        .address(format!("{}, {}, {}", location.name, location.address, location.city));

    Ok(Value::String(render(&link)))
}
