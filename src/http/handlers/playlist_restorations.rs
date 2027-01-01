use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Device, SavedPlaylist};

#[laravel::input]
#[validate(authenticated)]
pub struct RestorePlaylist {
    #[validate(required)]
    saved_playlist_id: u64,
    /// The name to save the current playlist under first, unless it's to be thrown away.
    #[validate(max_length(80))]
    save_as: Option<String>,
}

pub async fn store(mut device: Device, Valid(form): Valid<RestorePlaylist>) -> laravel::Result<Redirect> {
    let Some(playlist) = SavedPlaylist::query()
        .filter(SavedPlaylist::id.eq(form.saved_playlist_id))
        .first()
        .await?
    else {
        invalid!(saved_playlist_id => "Choose a saved playlist.");
    };

    if let Some(name) = form.save_as.filter(|name| !name.is_empty()) {
        let is_taken = SavedPlaylist::query()
            .filter(SavedPlaylist::name.eq(&name))
            .exists()
            .await?;
        if is_taken {
            invalid!(save_as => "There's already a saved playlist with this name.");
        }
        SavedPlaylist::save(&mut device, &name).await?;
    }
    playlist.restore(&mut device).await?;

    Ok(Redirect::back())
}
