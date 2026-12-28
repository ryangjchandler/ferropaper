use laravel::model::create;
use laravel::prelude::*;

use crate::models::{Device, PlaylistItem};

/// Copy an item to the end of its own playlist.
pub async fn store(device: Device, item: PlaylistItem) -> laravel::Result<Redirect> {
    copy_to(&device, item).await?;

    Ok(Redirect::back())
}

pub async fn copy_to(device: &Device, item: PlaylistItem) -> laravel::Result<()> {
    let position = device.playlist().await?.last().map_or(1, |item| item.position + 1);

    create!(PlaylistItem {
        device_id: device.id,
        position: position,
        shown_at: None,
        image_hash: None,
        changed_at: None,
        ..item.replicate()
    })
    .await?;

    Ok(())
}
