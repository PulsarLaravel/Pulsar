use std::marker::PhantomData;

use laravel::auth::Access;
use laravel::db::Builder;
use panel::permission::{Permissions, roles_field};
use panel::{Field, Resource};

use super::CompaniesResource;
use crate::models::User;
use crate::policies::{allowed, team_company};

pub struct UsersResource<C = super::FleetPermissions>(PhantomData<fn() -> C>);

async fn in_user_company(user: &User, record: &User, name: &str) -> laravel::Result<Access> {
    if let Some(company) = team_company()
        && record.company_id != Some(company)
    {
        return Ok(Access::deny_as_not_found());
    }

    allowed(user, name).await
}

impl<C: Permissions<User = User>> Resource for UsersResource<C> {
    type Model = User;
    type User = User;

    const KEY: &'static str = "users";
    const LABEL: &'static str = "Users";
    const GROUP: Option<&'static str> = Some("Customers");
    const ICON: Option<&'static str> = Some("users");
    const NAME: &'static str = "User";

    fn fields() -> Vec<Field<User, User>> {
        vec![
            Field::text("Name", User::name).required().max(120).searchable(),
            Field::text("Email", User::email)
                .required()
                .max(191)
                .unique()
                .searchable(),
            Field::belongs_to::<CompaniesResource>("Company", User::company_id).parent(),
            Field::text("Title", User::title).max(120).sortable(false),
            Field::markdown("Preferences", User::preferences),
            roles_field::<C>(),
        ]
    }

    fn query() -> Builder<User> {
        User::query()
    }

    fn record_id(user: &User) -> u64 {
        user.id
    }

    fn title(user: &User) -> String {
        user.name.clone()
    }

    async fn scope(_user: &User, query: Builder<User>) -> laravel::Result<Builder<User>> {
        let Some(company) = team_company() else {
            return Ok(query);
        };

        Ok(query.filter(User::company_id.eq(company)))
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        allowed(user, "view users").await
    }

    async fn create(_user: &User) -> laravel::Result<Access> {
        Ok(Access::deny("This action is unauthorized."))
    }

    async fn view(user: &User, record: &User) -> laravel::Result<Access> {
        in_user_company(user, record, "view users").await
    }

    async fn update(user: &User, record: &User) -> laravel::Result<Access> {
        in_user_company(user, record, "update users").await
    }

    async fn delete(_user: &User, _record: &User) -> laravel::Result<Access> {
        Ok(Access::deny("This action is unauthorized."))
    }
}
