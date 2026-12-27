use laravel::config::Section;
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::config::display::Display;
use crate::http::handlers::screens;
use crate::models::Device;
use crate::plugins;

pub async fn show(display: Section<Display>, request: Request) -> laravel::Result<Json<Value>> {
    let mut device = Device::authenticate(&request).await?;

    let plugin = device.plugin.as_ref().unwrap_or(&display.plugin);
    let choices = plugins::choices(device.id, plugin).await?;
    let image = match plugins::render(plugin, &choices).await? {
        Ok(image) => image,
        // A broken plugin shouldn't blank the display, so send the last screen that worked...
        Err(message) => {
            tracing::error!(%message, "a plugin failed");
            device.last_image.clone().ok_or_else(|| laravel::Error::msg(message))?
        }
    };

    let now = laravel::now().timestamp();
    let asleep_until = match device.quiet_hours() {
        Some(quiet_hours) => quiet_hours.end_after(now, &display.timezone)?,
        None => None,
    }
    .map(|end| end.timestamp());

    // A device's clock drifts, so it can wake just before quiet hours end. Don't send it back for a few seconds...
    let refresh_rate = asleep_until.map_or(i64::from(device.refresh_rate), |end| {
        (end.as_second() - now.as_second()).max(60)
    });
    let due_at = now.checked_add(refresh_rate.seconds())?;

    device.check_in(&request, image, asleep_until, due_at).await?;

    let filename = device.last_screen.as_deref().unwrap_or_default();

    Ok(Json(json!({
        "status": 0,
        "image_url": route!(screens::show, filename)?,
        "filename": filename,
        "refresh_rate": refresh_rate,
        "reset_firmware": false,
        "update_firmware": false,
        "firmware_url": null,
        "special_function": "none",
    })))
}
