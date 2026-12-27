use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::time::Timestamp;
use laravel::url;
use serde::Serialize;
use serde_json::json;

use crate::config::display::Display;
use crate::http::handlers::display::REFRESH_RATE_SECONDS;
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
    /// Whether it should have checked in again by now.
    is_overdue: bool,
    quiet_hours: Option<QuietHoursSummary>,
    /// The local time it wakes, while it sleeps through quiet hours.
    asleep_until: Option<String>,
    last_screen_url: Option<String>,
    battery_voltage: Option<f64>,
    battery_percent: Option<i32>,
    is_charging: Option<bool>,
    wifi_signal: Option<i32>,
    firmware_version: Option<String>,
}

#[derive(Serialize)]
struct QuietHoursSummary {
    from: String,
    until: String,
}

impl DeviceSummary {
    fn new(device: Device, timezone: &str) -> laravel::Result<Self> {
        let now = laravel::now().timestamp();
        let due_at = device
            .asleep_until
            .map(|time| time.as_second())
            .or_else(|| device.last_seen_at.map(|time| time.as_second() + REFRESH_RATE_SECONDS));
        let asleep_until = device
            .asleep_until
            .filter(|time| *time > now)
            .map(|time| time.in_tz(timezone))
            .transpose()?;

        let quiet_hours = device.quiet_hours().map(|hours| QuietHoursSummary {
            from: hours.from.strftime("%H:%M").to_string(),
            until: hours.until.strftime("%H:%M").to_string(),
        });

        Ok(Self {
            last_screen_url: device
                .last_image
                .and(device.last_screen)
                .map(|filename| format!("/api/screens/{filename}")),
            friendly_id: device.friendly_id,
            model: device.model,
            width: device.width,
            height: device.height,
            seconds_since_seen: device.last_seen_at.map(seconds_since),
            is_overdue: due_at.is_some_and(|due_at| now.as_second() > due_at + REFRESH_RATE_SECONDS),
            quiet_hours,
            asleep_until: asleep_until.map(|time| time.strftime("%H:%M").to_string()),
            battery_voltage: device.battery_voltage,
            battery_percent: device.battery_percent,
            is_charging: device.is_charging,
            wifi_signal: device.wifi_signal,
            firmware_version: device.firmware_version,
        })
    }
}

pub async fn index(display: Section<Display>) -> laravel::Result<Page> {
    let devices: Vec<DeviceSummary> = Device::query()
        .order_by(Device::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|device| DeviceSummary::new(device, &display.timezone))
        .collect::<laravel::Result<_>>()?;

    let plugin = &display.plugin;
    let error = plugins::render(plugin).await?.err();

    Ok(inertia::render(
        "Devices/Index",
        props! {
            devices,
            screen => json!({
                "plugin": plugin,
                "error": error,
                "width": screen::WIDTH,
                "height": screen::HEIGHT,
            }),
            timezone => display.timezone.clone(),
            server_url => url::to("/"),
        },
    ))
}

fn seconds_since(time: Timestamp) -> i64 {
    laravel::now().timestamp().as_second() - time.as_second()
}
