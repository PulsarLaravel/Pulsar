use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, MorphMany, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};

use crate::models::{Location, Reservation, Unavailability};

#[model]
pub struct Driver {
    pub id: u64,
    pub location_id: u64,
    pub name: String,
    #[default]
    pub phone: String,
    #[default]
    pub email: String,
    pub license_number: String,
    pub license_expiry: Date,
    #[default]
    pub rating: Decimal,
    #[default]
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub location: BelongsTo<Location>,
    #[has_many]
    pub reservations: HasMany<Reservation>,
    #[morph_many(Unavailability::unavailable)]
    pub unavailabilities: MorphMany<Unavailability>,
}

#[factory(Driver)]
pub struct DriverFactory;

impl DriverFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Driver> {
        create!(Driver {
            location: Location::factory(),
            name: fake.name(),
            phone: fake.phone_number(),
            email: fake.unique().email(),
            license_number: fake.unique().alphanumeric(10).to_uppercase(),
            license_expiry: fake.future_date(3.years()),
            rating: fake.decimal(4..=5, 2),
            status: "active",
        })
    }
}
