use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, MorphMany, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Location, Reservation, Unavailability};

#[model]
pub struct Vehicle {
    pub id: u64,
    pub location_id: u64,
    pub year: i64,
    pub make: String,
    pub model: String,
    pub vin: String,
    pub license_plate: String,
    #[default]
    pub color: String,
    #[default]
    pub mileage: i64,
    pub fuel_type: String,
    #[default]
    pub seats: i64,
    #[default]
    pub status: String,
    #[default]
    pub notes: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub location: BelongsTo<Location>,
    #[has_many]
    pub reservations: HasMany<Reservation>,
    #[morph_many(Unavailability::unavailable)]
    pub unavailabilities: MorphMany<Unavailability>,
}

#[factory(Vehicle)]
pub struct VehicleFactory;

impl VehicleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Vehicle> {
        create!(Vehicle {
            location: Location::factory(),
            year: fake.number(2022..=2027),
            make: *fake.pick(&["Mercedes-Benz", "Cadillac", "Tesla", "BMW", "Audi"]),
            model: *fake.pick(&["S-Class", "Escalade", "Model S", "7 Series", "A8"]),
            vin: fake.unique().alphanumeric(17).to_uppercase(),
            license_plate: fake.unique().alphanumeric(7).to_uppercase(),
            color: *fake.pick(&["#111111", "#f5f5f5", "#1e3a8a"]),
            mileage: fake.number(0..=60000),
            fuel_type: *fake.pick(&["gas", "diesel", "hybrid", "ev"]),
            seats: fake.number(4..=7),
            status: "available",
        })
    }
}
