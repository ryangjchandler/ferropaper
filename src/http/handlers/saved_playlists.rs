use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Device, SavedPlaylist, Webhook};

/// The most playlists to keep, as on TRMNL.
const MAX_SAVED: usize = 50;

#[laravel::input]
#[validate(authenticated)]
pub struct SavePlaylist {
    #[validate(required, max_length(80))]
    name: String,
}

pub async fn store(mut device: Device, Valid(form): Valid<SavePlaylist>) -> laravel::Result<Redirect> {
    let names = SavedPlaylist::query().pluck(SavedPlaylist::name).await?;
    if names.len() >= MAX_SAVED && !names.contains(&form.name) {
        invalid!(name => "You can save up to 50 playlists. Delete one first.");
    }

    SavedPlaylist::save(&mut device, &form.name).await?;

    Ok(Redirect::back())
}

pub async fn destroy(playlist: SavedPlaylist) -> laravel::Result<Redirect> {
    playlist.delete().await?;
    Webhook::prune().await?;

    Ok(Redirect::back())
}
