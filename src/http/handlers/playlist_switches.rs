use laravel::model::create;
use laravel::prelude::*;
use laravel::time::civil::{Date, Time};
use laravel::validation::invalid;

use crate::models::{Device, PlaylistSwitch, SavedPlaylist};
use crate::schedule::Dates;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreSwitch {
    #[validate(required)]
    saved_playlist_id: u64,
    #[validate(required)]
    time: Time,
    #[serde(default)]
    #[validate(distinct, each(between(1, 7)))]
    days: Vec<i8>,
    /// Whether it lasts from one date to another, instead of repeating each week.
    #[serde(default)]
    has_dates: bool,
    #[validate(required_if_accepted(has_dates))]
    first_date: Option<Date>,
    #[validate(required_if_accepted(has_dates))]
    last_date: Option<Date>,
    #[serde(default)]
    every_year: bool,
}

pub async fn store(device: Device, Valid(form): Valid<StoreSwitch>) -> laravel::Result<Redirect> {
    let dates = match (form.first_date, form.last_date) {
        (Some(first), Some(last)) if form.has_dates => {
            if first == last || (last < first && !form.every_year) {
                invalid!(last_date => "Choose a last day after the first.");
            }

            Some(Dates {
                first,
                last,
                every_year: form.every_year,
            })
        }
        _ if form.days.is_empty() => invalid!(days => "Choose at least one day."),
        _ => None,
    };
    let exists = SavedPlaylist::query()
        .filter(SavedPlaylist::id.eq(form.saved_playlist_id))
        .exists()
        .await?;
    if !exists {
        invalid!(saved_playlist_id => "Choose a saved playlist.");
    }

    create!(PlaylistSwitch {
        device_id: device.id,
        saved_playlist_id: form.saved_playlist_id,
        time: form.time,
        days: if dates.is_some() { Vec::new() } else { form.days },
        dates: dates,
        checked_at: laravel::now(),
        ..
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn destroy(_device: Device, switch: PlaylistSwitch) -> laravel::Result<Redirect> {
    switch.delete().await?;

    Ok(Redirect::back())
}
