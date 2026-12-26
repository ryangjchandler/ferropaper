use laravel::prelude::*;
use laravel::url;
use serde_json::{Value, json};

use crate::models::Device;

pub const IMAGE_PATH: &str = "/images/hello.png";

// The device only downloads a filename it hasn't saved, so change the timestamp with the image...
const FILENAME: &str = "screen-000001-1798324200";

const REFRESH_RATE_SECONDS: u32 = 900;

pub async fn show(request: Request) -> laravel::Result<Json<Value>> {
    Device::authenticate(&request).await?;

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
