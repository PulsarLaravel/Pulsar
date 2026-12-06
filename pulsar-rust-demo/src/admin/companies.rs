use laravel::auth::Access;
use laravel::db::Builder;
use panel::{Field, Resource};

use super::{LocationsResource, UsersResource};
use crate::models::{Company, Location, User};
use crate::policies::{CompanyPolicy, team_company};

pub struct CompaniesResource;

impl Resource for CompaniesResource {
    type Model = Company;
    type User = User;

    const KEY: &'static str = "companies";
    const LABEL: &'static str = "Companies";
    const GROUP: Option<&'static str> = Some("Customers");
    const ICON: Option<&'static str> = Some("building-2");
    const NAME: &'static str = "Company";

    fn fields() -> Vec<Field<Company, User>> {
        vec![
            Field::text("Name", Company::name)
                .required()
                .max(120)
                .unique()
                .searchable(),
            Field::text("Primary contact", Company::primary_contact).max(120),
            Field::text("Phone", Company::phone).max(30).hide_from_index(),
            Field::url("Website", Company::website).max(200).hide_from_index(),
            panel::media::image("Logo", "logo")
                .accept(["image/png", "image/jpeg"])
                .max_size(2 * 1024 * 1024),
            Field::datetime("Updated", Company::updated_at),
            Field::has_many::<LocationsResource>("Locations", Location::company_id),
            Field::has_many::<UsersResource>("Users", User::company_id).collapsed(),
            panel::activity::field::<super::FleetActivity, Company>(),
        ]
    }

    fn query() -> Builder<Company> {
        Company::query()
    }

    fn record_id(company: &Company) -> u64 {
        company.id
    }

    fn title(company: &Company) -> String {
        company.name.clone()
    }

    async fn scope(_user: &User, query: Builder<Company>) -> laravel::Result<Builder<Company>> {
        let Some(company_id) = team_company() else {
            return Ok(query);
        };

        Ok(query.filter(Company::id.eq(company_id)))
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        CompanyPolicy::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        CompanyPolicy::create(user).await
    }

    async fn view(user: &User, company: &Company) -> laravel::Result<Access> {
        CompanyPolicy::view(user, company).await
    }

    async fn update(user: &User, company: &Company) -> laravel::Result<Access> {
        CompanyPolicy::update(user, company).await
    }

    async fn delete(user: &User, _company: &Company) -> laravel::Result<Access> {
        CompanyPolicy::delete(user).await
    }
}
