use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Location, User};

#[model(table = "companies")]
pub struct Company {
    pub id: u64,
    pub name: String,
    #[default]
    pub primary_contact: String,
    #[default]
    pub phone: String,
    #[default]
    pub website: String,
    #[default]
    pub notes: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub locations: HasMany<Location>,
    #[has_many]
    pub users: HasMany<User>,
}

#[factory(Company)]
pub struct CompanyFactory;

impl CompanyFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Company> {
        create!(Company {
            name: fake.unique().company(),
            primary_contact: fake.name(),
            phone: fake.phone_number(),
            website: fake.url(),
        })
    }
}
