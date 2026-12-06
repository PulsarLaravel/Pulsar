use laravel::model::{Faker, IntoCreate, MorphTo, MorphType, create, factory, model, morph};
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::models::{Driver, Vehicle};

#[morph]
pub enum Unavailable {
    Vehicle(Vehicle),
    Driver(Driver),
}

#[model(table = "unavailabilities")]
pub struct Unavailability {
    pub id: u64,
    pub unavailable_type: MorphType<Unavailable>,
    pub unavailable_id: u64,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    pub reason: String,
    #[default]
    pub notes: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[morph_to]
    pub unavailable: MorphTo<Unavailable>,
}

#[factory(Unavailability)]
pub struct UnavailabilityFactory;

impl UnavailabilityFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Unavailability> {
        let starts_at = fake.future(30.days());
        create!(Unavailability {
            unavailable: Vehicle::factory(),
            starts_at: starts_at,
            ends_at: starts_at.plus(72.hours()),
            reason: *fake.pick(&["cleaning", "maintenance", "other"]),
        })
    }
}
