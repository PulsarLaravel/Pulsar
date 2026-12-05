use std::future::Future;
use std::pin::Pin;

use panel::SelectOption;
use serde_json::json;

use crate::models::{Location, User};

pub fn location_options(user: &User) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<SelectOption>>> + Send + '_>> {
    Box::pin(async move {
        let mut query = Location::query();
        if let Some(company_id) = user.company_id {
            query = query.filter(Location::company_id.eq(company_id));
        }
        let locations = query.order_by(Location::name).get().await?;

        Ok(locations
            .into_iter()
            .map(|location| SelectOption {
                value: json!(location.id),
                label: location.name,
            })
            .collect())
    })
}

/// The ids of the locations a company admin may work with; `None` for a super admin, who sees all of them.
pub async fn company_location_ids(user: &User) -> laravel::Result<Option<Vec<u64>>> {
    let Some(company_id) = user.company_id else {
        return Ok(None);
    };
    let locations = Location::query()
        .filter(Location::company_id.eq(company_id))
        .get()
        .await?;

    Ok(Some(locations.iter().map(|location| location.id).collect()))
}
