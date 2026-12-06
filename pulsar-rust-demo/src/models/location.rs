use std::collections::BTreeMap;

use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Company, Driver, Vehicle};

pub type OpeningHours = BTreeMap<String, Vec<String>>;

#[model]
pub struct Location {
    pub id: u64,
    pub company_id: u64,
    pub name: String,
    pub address: String,
    pub city: String,
    pub timezone: String,
    #[default]
    pub phone: String,
    pub opening_hours: Json<OpeningHours>,
    #[default]
    pub pickup_instructions: Json<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub company: BelongsTo<Company>,
    #[has_many]
    pub vehicles: HasMany<Vehicle>,
    #[has_many]
    pub drivers: HasMany<Driver>,
}

pub fn always_open() -> OpeningHours {
    [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ]
    .into_iter()
    .map(|day| (day.to_string(), vec!["00:00-24:00".to_string()]))
    .collect()
}

#[factory(Location)]
pub struct LocationFactory;

impl LocationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Location> {
        let hours = Json(always_open());
        create!(Location {
            company: Company::factory(),
            name: format!("{} Garage", fake.city()),
            address: fake.street_address(),
            city: fake.city(),
            timezone: "UTC",
            phone: fake.phone_number(),
            opening_hours: hours,
        })
    }
}
