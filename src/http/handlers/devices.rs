use laravel::inertia::{self, Page, props};
use laravel::time::Timestamp;
use laravel::url;
use serde::Serialize;
use serde_json::json;

use crate::clock::{self, Clock};
use crate::http::handlers::display;
use crate::models::Device;

// The page is public and a MAC address is enough to fetch a device's API key, so never include it...
#[derive(Serialize)]
struct DeviceSummary {
    friendly_id: String,
    model: Option<String>,
    width: Option<i32>,
    height: Option<i32>,
    seconds_since_seen: Option<i64>,
    last_screen_url: Option<String>,
}

impl From<Device> for DeviceSummary {
    fn from(device: Device) -> Self {
        Self {
            last_screen_url: device
                .last_screen
                .as_deref()
                .and_then(Clock::from_filename)
                .map(screen_url),
            friendly_id: device.friendly_id,
            model: device.model,
            width: device.width,
            height: device.height,
            seconds_since_seen: device.last_seen_at.map(seconds_since),
        }
    }
}

pub async fn index() -> laravel::Result<Page> {
    let devices: Vec<DeviceSummary> = Device::query()
        .order_by(Device::id.asc())
        .get()
        .await?
        .into_iter()
        .map(DeviceSummary::from)
        .collect();

    Ok(inertia::render(
        "Devices/Index",
        props! {
            devices,
            screen => json!({
                "next_url": screen_url(Clock::now()),
                "width": clock::WIDTH,
                "height": clock::HEIGHT,
            }),
            refresh_rate => display::REFRESH_RATE_SECONDS,
            server_url => url::to("/"),
        },
    ))
}

fn screen_url(clock: Clock) -> String {
    format!("/api/screens/{}", clock.timestamp())
}

fn seconds_since(time: Timestamp) -> i64 {
    laravel::now().timestamp().as_second() - time.as_second()
}
