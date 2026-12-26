use laravel::config::Section;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::clock::Clock;
use crate::config::display::Display;
use crate::http::handlers;
use crate::models::Device;
use crate::test_card;

pub const REFRESH_RATE_SECONDS: u32 = 300;

pub async fn show(display: Section<Display>, request: Request) -> laravel::Result<Json<Value>> {
    let mut device = Device::authenticate(&request).await?;
    let (filename, image_url) = if display.test_card {
        (test_card::filename(), route!(handlers::test_card::show)?)
    } else {
        let clock = Clock::now();
        (clock.filename(), route!(handlers::screens::show, clock.timestamp())?)
    };

    device.check_in(&request, &filename).await?;

    Ok(Json(json!({
        "status": 0,
        "image_url": image_url,
        "filename": filename,
        "refresh_rate": REFRESH_RATE_SECONDS,
        "reset_firmware": false,
        "update_firmware": false,
        "firmware_url": null,
        "special_function": "none",
    })))
}
