use std::hash::{DefaultHasher, Hash, Hasher};

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::time::Timestamp;
use laravel::url;
use serde::Serialize;
use serde_json::json;

use crate::config::display::Display;
use crate::http::handlers::display;
use crate::models::Device;
use crate::{plugins, screen};

// The page is public and a MAC address is enough to fetch a device's API key, so never include it...
#[derive(Serialize)]
struct DeviceSummary {
    friendly_id: String,
    model: Option<String>,
    width: Option<i32>,
    height: Option<i32>,
    seconds_since_seen: Option<i64>,
    last_screen_url: Option<String>,
    battery_voltage: Option<f64>,
    battery_percent: Option<i32>,
    is_charging: Option<bool>,
    wifi_signal: Option<i32>,
    firmware_version: Option<String>,
}

impl From<Device> for DeviceSummary {
    fn from(device: Device) -> Self {
        Self {
            last_screen_url: device
                .last_image
                .and(device.last_screen)
                .map(|filename| format!("/api/screens/{filename}")),
            friendly_id: device.friendly_id,
            model: device.model,
            width: device.width,
            height: device.height,
            seconds_since_seen: device.last_seen_at.map(seconds_since),
            battery_voltage: device.battery_voltage,
            battery_percent: device.battery_percent,
            is_charging: device.is_charging,
            wifi_signal: device.wifi_signal,
            firmware_version: device.firmware_version,
        }
    }
}

pub async fn index(display: Section<Display>) -> laravel::Result<Page> {
    let devices: Vec<DeviceSummary> = Device::query()
        .order_by(Device::id.asc())
        .get()
        .await?
        .into_iter()
        .map(DeviceSummary::from)
        .collect();

    let plugin = &display.plugin;
    let (next_url, error) = match plugins::render(plugin).await? {
        // The hash changes with the image, so the page loads each new one...
        Ok(image) => {
            let mut hasher = DefaultHasher::new();
            image.hash(&mut hasher);

            (Some(format!("/api/previews/{plugin}?v={:016x}", hasher.finish())), None)
        }
        Err(message) => (None, Some(message)),
    };

    Ok(inertia::render(
        "Devices/Index",
        props! {
            devices,
            screen => json!({
                "plugin": plugin,
                "next_url": next_url,
                "error": error,
                "width": screen::WIDTH,
                "height": screen::HEIGHT,
            }),
            refresh_rate => display::REFRESH_RATE_SECONDS,
            server_url => url::to("/"),
        },
    ))
}

fn seconds_since(time: Timestamp) -> i64 {
    laravel::now().timestamp().as_second() - time.as_second()
}
