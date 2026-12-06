use laravel::time::civil::Date;
use panel::Tool;
use panel::schema::Object;
use serde::Deserialize;
use serde_json::Value;

use crate::admin::VehiclesResource;
use crate::models::User;

#[derive(Deserialize)]
pub struct AvailableVehicles {
    from: Date,
    to: Date,
    location_id: Option<u64>,
}

pub struct FindAvailableVehicles;

impl Tool for FindAvailableVehicles {
    type User = User;
    type Input = AvailableVehicles;

    const NAME: &'static str = "find_available_vehicles";
    const TITLE: &'static str = "Find available vehicles";
    const DESCRIPTION: &'static str =
        "List the vehicles with no reservation or unavailability between two dates, optionally at one location.";
    const READ_ONLY: bool = true;

    fn features() -> Vec<&'static str> {
        vec!["vehicles", "reservations"]
    }

    fn schema() -> Object {
        panel::schema::object()
            .date("from", "The first day the vehicle is needed.")
            .date("to", "The last day the vehicle is needed.")
            .integer("location_id", "Only vehicles at this location.")
            .optional()
    }

    async fn handle(user: User, input: AvailableVehicles) -> laravel::Result<Vec<Value>> {
        let mut filters = vec![
            ("available_from", input.from.to_string()),
            ("available_to", input.to.to_string()),
        ];
        if let Some(location) = input.location_id {
            filters.push(("location_id", location.to_string()));
        }

        Ok(vec![
            panel::search_records::<VehiclesResource>(&user, "", &filters, 1).await?,
        ])
    }
}
