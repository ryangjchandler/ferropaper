use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::time::Timestamp;
use laravel::url;
use serde::Serialize;

use crate::config::display::Display;
use crate::models::{CheckIn, Device};

// A MAC address is enough to fetch a device's API key, so never include it...
#[derive(Serialize)]
struct DeviceSummary {
    friendly_id: String,
    name: String,
    model: Option<String>,
    width: Option<i32>,
    height: Option<i32>,
    seconds_since_seen: Option<i64>,
    /// Whether it should have checked in again by now.
    is_overdue: bool,
    /// The local time it wakes, while it sleeps through quiet hours.
    asleep_until: Option<String>,
    /// The local time it should check in next, unless that has passed.
    next_check_in: Option<String>,
    /// The size of the screens it's sent.
    screen: ScreenSize,
    rotation: i32,
    last_screen_url: Option<String>,
    last_screen_name: Option<String>,
    battery_voltage: Option<f64>,
    battery_percent: Option<i32>,
    is_charging: Option<bool>,
    wifi_signal: Option<i32>,
    firmware_version: Option<String>,
}

#[derive(Serialize)]
struct ScreenSize {
    width: u32,
    height: u32,
}

impl DeviceSummary {
    fn new(device: Device, last_screen_name: Option<String>, timezone: &str) -> laravel::Result<Self> {
        let now = laravel::now().timestamp();
        let upcoming = |time: Option<Timestamp>| -> laravel::Result<Option<String>> {
            match time.filter(|time| *time > now) {
                Some(time) => Ok(Some(time.in_tz(timezone)?.strftime("%H:%M").to_string())),
                None => Ok(None),
            }
        };

        // A device's clock drifts further the longer it sleeps, so allow for that before calling it late...
        let is_overdue = match (device.last_seen_at, device.due_at) {
            (Some(seen_at), Some(due_at)) => {
                let grace = ((due_at.as_second() - seen_at.as_second()) / 10).max(300);

                now.as_second() > due_at.as_second() + grace
            }
            _ => false,
        };

        let (width, height) = device.canvas().size();

        Ok(Self {
            name: device.label().name,
            screen: ScreenSize { width, height },
            rotation: device.rotation,
            last_screen_name,
            last_screen_url: device
                .last_image
                .and(device.last_screen)
                .map(|filename| format!("/api/screens/{filename}")),
            friendly_id: device.friendly_id,
            model: device.model,
            width: device.width,
            height: device.height,
            seconds_since_seen: device.last_seen_at.map(seconds_since),
            is_overdue,
            asleep_until: upcoming(device.asleep_until)?,
            next_check_in: upcoming(device.due_at)?,
            battery_voltage: device.battery_voltage,
            battery_percent: device.battery_percent,
            is_charging: device.is_charging,
            wifi_signal: device.wifi_signal,
            firmware_version: device.firmware_version,
        })
    }
}

#[laravel::auth::page(home)]
pub async fn index(display: Section<Display>) -> laravel::Result<Page> {
    let mut devices = Vec::new();

    for device in Device::query().order_by(Device::id.asc()).get().await? {
        let last_screen_name = CheckIn::query()
            .filter(CheckIn::device_id.eq(device.id))
            .order_by(CheckIn::id.desc())
            .first()
            .await?
            .map(|check_in| check_in.screen);
        devices.push(DeviceSummary::new(device, last_screen_name, &display.timezone)?);
    }

    Ok(inertia::render(
        "Devices/Index",
        props! { devices, server_url => url::to("/") },
    ))
}

/// Show what a device shows and nothing else, to fill a tablet or a spare monitor.
pub async fn mirror(device: Device) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Devices/Mirror",
        props! {
            name => device.label().name,
            rotation => device.rotation,
            screen_url => device
                .last_image
                .and(device.last_screen)
                .map(|filename| format!("/api/screens/{filename}")),
        },
    ))
}

fn seconds_since(time: Timestamp) -> i64 {
    laravel::now().timestamp().as_second() - time.as_second()
}
