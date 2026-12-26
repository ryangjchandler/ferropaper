use laravel::prelude::*;
use laravel::url;
use serde_json::{Value, json};

use crate::models::Device;

pub const IMAGE_PATH: &str = "/images/hello.png";

pub const IMAGE_SIZE: (i32, i32) = (800, 480);

// The device only downloads a filename it hasn't saved, so change the timestamp with the image...
pub const FILENAME: &str = "screen-000001-1798324200";

pub const REFRESH_RATE_SECONDS: u32 = 900;

pub async fn show(request: Request) -> laravel::Result<Json<Value>> {
    let mut device = Device::authenticate(&request).await?;

    device.check_in(&request, FILENAME).await?;

    Ok(Json(json!({
        "status": 0,
        "image_url": url::to(IMAGE_PATH),
        "filename": FILENAME,
        "refresh_rate": REFRESH_RATE_SECONDS,
        "reset_firmware": false,
        "update_firmware": false,
        "firmware_url": null,
        "special_function": "none",
    })))
}
