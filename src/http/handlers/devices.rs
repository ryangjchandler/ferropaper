use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::time::Timestamp;
use laravel::url;
use serde::Serialize;
use serde_json::json;

use crate::clock::Clock;
use crate::config::display::Display;
use crate::http::handlers::display;
use crate::models::Device;
use crate::{screen, test_card};

const TEST_CARD_URL: &str = "/api/screens/test-card";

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
            last_screen_url: device.last_screen.as_deref().and_then(sent_screen_url),
            friendly_id: device.friendly_id,
            model: device.model,
            width: device.width,
            height: device.height,
            seconds_since_seen: device.last_seen_at.map(seconds_since),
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

    let next_url = if display.test_card {
        TEST_CARD_URL.to_owned()
    } else {
        clock_url(Clock::now())
    };

    Ok(inertia::render(
        "Devices/Index",
        props! {
            devices,
            screen => json!({
                "next_url": next_url,
                "width": screen::WIDTH,
                "height": screen::HEIGHT,
            }),
            refresh_rate => display::REFRESH_RATE_SECONDS,
            server_url => url::to("/"),
        },
    ))
}

fn sent_screen_url(filename: &str) -> Option<String> {
    if test_card::is_filename(filename) {
        return Some(TEST_CARD_URL.to_owned());
    }

    Clock::from_filename(filename).map(clock_url)
}

fn clock_url(clock: Clock) -> String {
    format!("/api/screens/{}", clock.timestamp())
}

fn seconds_since(time: Timestamp) -> i64 {
    laravel::now().timestamp().as_second() - time.as_second()
}
