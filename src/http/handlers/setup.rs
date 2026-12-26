use laravel::prelude::*;
use laravel::url;
use serde_json::{Value, json};

use crate::http::handlers::display;
use crate::models::Device;

pub async fn show(request: Request) -> laravel::Result<Json<Value>> {
    let device = Device::register(&request).await?;

    Ok(Json(json!({
        "status": 200,
        "api_key": device.api_key,
        "friendly_id": device.friendly_id,
        "image_url": url::to(display::IMAGE_PATH),
        "message": "Connected to Ferropaper",
        // There are no accounts to pair with, so the device goes straight to its first screen...
        "is_paired": true,
    })))
}
