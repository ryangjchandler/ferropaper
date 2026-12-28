use laravel::model::create;
use laravel::prelude::*;
use laravel::time::civil::Time;
use laravel::validation::invalid;

use crate::models::{Device, PlaylistSwitch, SavedPlaylist};

#[laravel::input]
#[validate(anyone)]
pub struct StoreSwitch {
    #[validate(required)]
    saved_playlist_id: u64,
    #[validate(required)]
    time: Time,
    #[serde(default)]
    #[validate(distinct, each(between(1, 7)))]
    days: Vec<i8>,
}

pub async fn store(device: Device, Valid(form): Valid<StoreSwitch>) -> laravel::Result<Redirect> {
    if form.days.is_empty() {
        invalid!(days => "Choose at least one day.");
    }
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
        days: form.days,
        checked_at: laravel::now(),
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn destroy(_device: Device, switch: PlaylistSwitch) -> laravel::Result<Redirect> {
    switch.delete().await?;

    Ok(Redirect::back())
}
