use laravel::auth::Access;
use laravel::db::Builder;
use panel::{Field, Resource};

use super::LocationsResource;
use crate::models::{Company, Location, User};
use crate::policies::CompanyPolicy;

pub struct CompaniesResource;

impl Resource for CompaniesResource {
    type Model = Company;
    type User = User;

    const KEY: &'static str = "companies";
    const LABEL: &'static str = "Companies";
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
            Field::text("Website", Company::website).max(200).hide_from_index(),
            Field::datetime("Updated", Company::updated_at),
            Field::has_many::<LocationsResource>("Locations", Location::company_id),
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

    async fn scope(user: &User, query: Builder<Company>) -> laravel::Result<Builder<Company>> {
        let Some(company_id) = user.company_id else {
            return Ok(query);
        };

        Ok(query.filter(Company::id.eq(company_id)))
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        Ok(Access::from(user.is_admin))
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        Ok(Access::from(CompanyPolicy::super_admin(user)))
    }

    async fn view(user: &User, company: &Company) -> laravel::Result<Access> {
        Ok(CompanyPolicy::manages(user, company.id))
    }

    async fn update(user: &User, company: &Company) -> laravel::Result<Access> {
        Ok(CompanyPolicy::manages(user, company.id))
    }

    async fn delete(user: &User, _company: &Company) -> laravel::Result<Access> {
        Ok(Access::from(CompanyPolicy::super_admin(user)))
    }
}
