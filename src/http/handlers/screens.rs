use laravel::prelude::*;

use crate::models::Device;

/// The last screen a device was sent, exactly as it was sent.
pub async fn show(Params(filename): Params<String>) -> laravel::Result<Response> {
    let image = Device::query()
        .filter(Device::last_screen.eq(filename))
        .first()
        .await?
        .and_then(|device| device.last_image)
        .or_abort(404)?;

    Ok(image.with_header("content-type", "image/png"))
}
