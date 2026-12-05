use laravel::time::civil::Date;
use panel::Tool;
use panel::schema::Object;
use serde::Deserialize;
use serde_json::Value;

use crate::admin::CarsResource;
use crate::models::User;

#[derive(Deserialize)]
pub struct AvailableCars {
    from: Date,
    to: Date,
    location_id: Option<u64>,
}

pub struct FindAvailableCars;

impl Tool for FindAvailableCars {
    type User = User;
    type Input = AvailableCars;

    const NAME: &'static str = "find_available_cars";
    const TITLE: &'static str = "Find available cars";
    const DESCRIPTION: &'static str =
        "List the cars with no reservation or unavailability between two dates, optionally at one location.";
    const READ_ONLY: bool = true;

    fn features() -> Vec<&'static str> {
        vec!["cars", "reservations"]
    }

    fn schema() -> Object {
        panel::schema::object()
            .date("from", "The first day the car is needed.")
            .date("to", "The last day the car is needed.")
            .integer("location_id", "Only cars at this location.")
            .optional()
    }

    async fn handle(user: User, input: AvailableCars) -> laravel::Result<Vec<Value>> {
        let mut filters = vec![
            ("available_from", input.from.to_string()),
            ("available_to", input.to.to_string()),
        ];
        if let Some(location) = input.location_id {
            filters.push(("location_id", location.to_string()));
        }

        Ok(vec![
            panel::search_records::<CarsResource>(&user, "", &filters, 1).await?,
        ])
    }
}
