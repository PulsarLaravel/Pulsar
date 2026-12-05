use laravel::auth::Access;
use laravel::db::{Builder, col};
use laravel::time::{Dates, ToSpan};
use panel::{Field, Lens, Resource};

use super::CarsResource;
use super::locations::company_location_ids;
use crate::models::{Car, Reservation, User};
use crate::policies::ReservationPolicy;

pub struct ReservationsResource;

impl Resource for ReservationsResource {
    type Model = Reservation;
    type User = User;

    const KEY: &'static str = "reservations";
    const LABEL: &'static str = "Reservations";
    const NAME: &'static str = "Reservation";

    fn fields() -> Vec<Field<Reservation, User>> {
        vec![
            Field::belongs_to::<CarsResource>("Car", Reservation::car_id),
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
        ]
    }

    fn lenses() -> Vec<Lens<Reservation, User>> {
        vec![
            Lens::new("overdue", "Overdue returns", overdue_returns),
            Lens::new("airport-pickups", "Upcoming airport pickups", airport_pickups),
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

    async fn scope(user: &User, query: Builder<Reservation>) -> laravel::Result<Builder<Reservation>> {
        let Some(locations) = company_location_ids(user).await? else {
            return Ok(query);
        };
        let cars: Vec<u64> = Car::query()
            .filter(Car::location_id.is_in(locations))
            .get()
            .await?
            .iter()
            .map(|car| car.id)
            .collect();

        Ok(query.filter(Reservation::car_id.is_in(cars)))
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        Ok(Access::from(user.is_admin))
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
        .order_by(Reservation::ends_at.asc())
}

fn airport_pickups(_user: &User, query: Builder<Reservation>) -> Builder<Reservation> {
    let now = laravel::now().timestamp();

    query
        .filter(Reservation::status.eq("pending"))
        .filter(Reservation::flight_number.is_not_null())
        .filter(col("flight_number").ne(""))
        .filter(Reservation::starts_at.ge(now))
        .filter(Reservation::starts_at.le(now.plus(48.hours())))
        .order_by(Reservation::starts_at.asc())
}
