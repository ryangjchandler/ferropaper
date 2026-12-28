use laravel::prelude::*;

use crate::models::{Device, PlaylistItem};

/// Fetch an item's data again now, instead of when it's due.
pub async fn store(device: Device, mut item: PlaylistItem) -> laravel::Result<Redirect> {
    item.fetch_again(&device, device.canvas_for(&item)).await?;

    Ok(Redirect::back())
}
