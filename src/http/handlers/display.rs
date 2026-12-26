use laravel::prelude::*;
use serde_json::{Value, json};

use crate::clock::Clock;
use crate::http::handlers::screens;
use crate::models::Device;

pub const REFRESH_RATE_SECONDS: u32 = 300;

pub async fn show(request: Request) -> laravel::Result<Json<Value>> {
    let mut device = Device::authenticate(&request).await?;
    let clock = Clock::now();

    device.check_in(&request, &clock.filename()).await?;

    Ok(Json(json!({
        "status": 0,
        "image_url": route!(screens::show, clock.timestamp())?,
        "filename": clock.filename(),
        "refresh_rate": REFRESH_RATE_SECONDS,
        "reset_firmware": false,
        "update_firmware": false,
        "firmware_url": null,
        "special_function": "none",
    })))
}
