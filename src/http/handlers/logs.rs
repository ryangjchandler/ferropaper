use laravel::prelude::*;
use serde_json::Value;

use crate::models::Device;

#[laravel::input]
struct Upload {
    logs: Vec<Value>,
}

pub async fn store(request: Request) -> laravel::Result<StatusCode> {
    let device = Device::authenticate(&request).await?;
    let upload: Upload = request.json()?;

    for entry in upload.logs {
        tracing::warn!(device = device.friendly_id, %entry, "device log");
    }

    Ok(StatusCode::NO_CONTENT)
}
