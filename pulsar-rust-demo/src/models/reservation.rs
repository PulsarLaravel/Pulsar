use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::models::{Driver, User, Vehicle};

#[model]
pub struct Reservation {
    pub id: u64,
    pub user_id: u64,
    pub vehicle_id: u64,
    pub driver_id: Option<u64>,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    #[default]
    pub status: String,
    pub flight_number: Option<String>,
    pub arrival_at: Option<Timestamp>,
    pub check_out_at: Option<Timestamp>,
    pub check_out_odometer: Option<i64>,
    pub check_out_fuel: Option<i64>,
    #[default]
    pub check_out_notes: String,
    pub check_in_at: Option<Timestamp>,
    pub check_in_odometer: Option<i64>,
    pub check_in_fuel: Option<i64>,
    #[default]
    pub check_in_notes: String,
    pub damage_report: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub vehicle: BelongsTo<Vehicle>,
    #[belongs_to]
    pub driver: BelongsTo<Option<Driver>>,
}

#[factory(Reservation)]
pub struct ReservationFactory;

impl ReservationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Reservation> {
        let starts_at = fake.future(30.days());
        create!(Reservation {
            user: User::factory().executive(),
            vehicle: Vehicle::factory(),
            starts_at: starts_at,
            ends_at: starts_at.plus(48.hours()),
            status: "pending",
        })
    }
}
