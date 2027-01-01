use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::playlist_item_copies::copy_to;
use crate::models::Device;

#[laravel::input]
#[validate(authenticated)]
pub struct CopyPlaylist {
    /// The friendly ID of the device to add this device's items to.
    #[validate(required)]
    to: String,
}

pub async fn store(device: Device, Valid(form): Valid<CopyPlaylist>) -> laravel::Result<Redirect> {
    let Some(other) = Device::query()
        .filter(Device::friendly_id.eq(&form.to) & Device::id.ne(device.id))
        .first()
        .await?
    else {
        invalid!(to => "Choose another device.");
    };

    for item in device.playlist().await? {
        copy_to(&other, item).await?;
    }

    Ok(Redirect::back())
}
