use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::notification::Receives;
use laravel::time::Timestamp;
use panel::PanelChannel;

use crate::models::Company;

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub company_id: Option<u64>,
    #[default]
    pub title: String,
    #[default]
    pub phone: String,
    #[default]
    pub preferences: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub company: BelongsTo<Option<Company>>,
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn executive(self) -> Self {
        self.state(|user, _| user.company(Company::factory()))
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.title("Fleet Coordinator"))
            .after_creating(|user| async move {
                crate::admin::assign_role(&user, crate::policies::SYSTEM_TEAM, "super-admin").await
            })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}

impl Receives<PanelChannel> for User {
    fn route(&self) -> Option<String> {
        Some(self.id.to_string())
    }
}
