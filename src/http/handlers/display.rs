use laravel::config::Section;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::config::display::Display;
use crate::http::handlers::screens;
use crate::models::Device;
use crate::plugins;

pub const REFRESH_RATE_SECONDS: u32 = 300;

pub async fn show(display: Section<Display>, request: Request) -> laravel::Result<Json<Value>> {
    let mut device = Device::authenticate(&request).await?;

    let image = match plugins::render(&display.plugin).await? {
        Ok(image) => image,
        // A broken plugin shouldn't blank the display, so send the last screen that worked...
        Err(message) => {
            tracing::error!(%message, "a plugin failed");
            device.last_image.clone().ok_or_else(|| laravel::Error::msg(message))?
        }
    };

    device.check_in(&request, image).await?;

    let filename = device.last_screen.as_deref().unwrap_or_default();

    Ok(Json(json!({
        "status": 0,
        "image_url": route!(screens::show, filename)?,
        "filename": filename,
        "refresh_rate": REFRESH_RATE_SECONDS,
        "reset_firmware": false,
        "update_firmware": false,
        "firmware_url": null,
        "special_function": "none",
    })))
}
