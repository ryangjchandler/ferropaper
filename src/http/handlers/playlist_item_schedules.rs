use laravel::model::update;
use laravel::prelude::*;
use laravel::time::civil::{Date, Time};
use laravel::validation::invalid;

use crate::models::{Device, PlaylistItem};
use crate::schedule::{Dates, Hours, Schedule};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateSchedule {
    /// In seconds, from 5 minutes to a day.
    #[validate(between(300, 86_400))]
    duration: Option<i32>,
    #[serde(default)]
    is_scheduled: bool,
    #[serde(default)]
    #[validate(distinct, each(between(1, 7)))]
    days: Vec<i8>,
    #[serde(default)]
    #[validate(max_items(4))]
    hours: Vec<HoursInput>,
    first_date: Option<Date>,
    last_date: Option<Date>,
    #[serde(default)]
    every_year: bool,
    #[serde(default)]
    is_important: bool,
}

#[laravel::input]
pub struct HoursInput {
    #[validate(required, label = "start time")]
    from: Time,
    #[validate(required, label = "end time")]
    until: Time,
}

pub async fn update(
    _device: Device,
    mut item: PlaylistItem,
    Valid(form): Valid<UpdateSchedule>,
) -> laravel::Result<Redirect> {
    let schedule = if form.is_scheduled {
        if form.days.is_empty() {
            invalid!(days => "Choose at least one day.");
        }
        if form.hours.is_empty() {
            invalid!(hours => "Choose at least one time.");
        }
        let dates = match (form.first_date, form.last_date) {
            (Some(first), Some(last)) if last < first && !form.every_year => {
                invalid!(last_date => "Choose a last day that isn't before the first.")
            }
            (Some(first), Some(last)) => Some(Dates {
                first,
                last,
                every_year: form.every_year,
            }),
            (None, None) => None,
            (None, Some(_)) => invalid!(first_date => "Choose the first day too."),
            (Some(_), None) => invalid!(last_date => "Choose the last day too."),
        };

        Some(Schedule {
            days: form.days,
            hours: form
                .hours
                .into_iter()
                .map(|hours| Hours {
                    from: hours.from,
                    until: hours.until,
                })
                .collect(),
            dates,
        })
    } else {
        None
    };

    update!(item {
        duration: form.duration,
        is_important: form.is_important && schedule.is_some(),
        schedule: schedule,
    })
    .await?;

    Ok(Redirect::back())
}
