use serde_json::Value;
use spatie_opening_hours::{Day, OpeningHours, OpeningHoursForDay};

use crate::models::Location;

pub(super) fn parse_hours(location: &Location) -> laravel::Result<OpeningHours> {
    let mut definition = serde_json::to_value(&*location.opening_hours)?;
    definition["timezone"] = Value::String(location.timezone.clone());

    Ok(OpeningHours::create(definition)?)
}

pub fn hours_summary(location: &Location) -> laravel::Result<Value> {
    if location.opening_hours.is_empty() {
        return Ok(Value::Null);
    }
    let hours = OpeningHours::create(serde_json::to_value(&*location.opening_hours)?)?;
    let groups: Vec<String> = hours
        .for_week_consecutive_days()
        .iter()
        .map(|group| format!("{} {}", day_run(&group.days), day_hours(group.opening_hours)))
        .collect();

    Ok(Value::String(groups.join("; ")))
}

fn day_run(days: &[Day]) -> String {
    let first = short_name(days[0]);
    let Some(last) = days.last().filter(|_| days.len() > 1) else {
        return first;
    };

    format!("{first}–{}", short_name(*last))
}

fn short_name(day: Day) -> String {
    let name = day.name();

    format!("{}{}", name[..1].to_uppercase(), &name[1..3])
}

fn day_hours(hours: &OpeningHoursForDay) -> String {
    if hours.is_empty() {
        return "closed".to_owned();
    }

    hours
        .into_iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
