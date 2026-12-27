use std::collections::HashMap;

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::time::Timestamp;
use laravel::url;
use serde::Serialize;
use serde_json::json;

use crate::config::display::Display;
use crate::models::{Device, InstalledPlugin, PluginApproval};
use crate::plugins::{self, PermissionRequest, Permissions, SettingSummary};
use crate::screen;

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
    plugin: String,
    /// What went wrong, if its plugin is allowed to run and fails.
    plugin_error: Option<String>,
    /// The settings of its plugin.
    settings: Vec<SettingSummary>,
    /// In seconds.
    refresh_rate: i32,
    quiet_hours: Option<QuietHoursSummary>,
    /// The local time it wakes, while it sleeps through quiet hours.
    asleep_until: Option<String>,
    /// The local time it should check in next, unless that has passed.
    next_check_in: Option<String>,
    last_screen_url: Option<String>,
    battery_voltage: Option<f64>,
    battery_percent: Option<i32>,
    is_charging: Option<bool>,
    wifi_signal: Option<i32>,
    firmware_version: Option<String>,
}

#[derive(Serialize)]
struct ApprovalSummary {
    plugin: String,
    permissions: Permissions,
}

#[derive(Serialize)]
struct InstalledSummary {
    name: String,
    version: String,
    commit: String,
}

#[derive(Serialize)]
struct QuietHoursSummary {
    from: String,
    until: String,
}

impl DeviceSummary {
    fn new(
        device: Device,
        plugin: String,
        plugin_error: Option<String>,
        settings: Vec<SettingSummary>,
        timezone: &str,
    ) -> laravel::Result<Self> {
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
            is_overdue,
            plugin,
            plugin_error,
            settings,
            refresh_rate: device.refresh_rate,
            quiet_hours,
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

pub async fn index(display: Section<Display>) -> laravel::Result<Page> {
    let mut devices = Vec::new();
    let mut requests: HashMap<String, PermissionRequest> = HashMap::new();
    let mut errors = HashMap::new();

    for device in Device::query().order_by(Device::id.asc()).get().await? {
        let plugin = device.plugin.clone().unwrap_or_else(|| display.plugin.clone());

        let choices = plugins::choices(device.id, &plugin).await?;
        let settings = plugins::settings(&plugin)
            .await?
            .unwrap_or_default()
            .summarize(&choices);
        // Devices that show the same thing only need it checked once...
        let key = (plugin.clone(), choices.to_string());

        if !errors.contains_key(&key) {
            // A plugin that's waiting to be allowed hasn't gone wrong...
            let error = match plugins::permission_request(&plugin).await? {
                Some(request) => {
                    requests.insert(plugin.clone(), request);
                    None
                }
                None => plugins::render(&plugin, &choices).await?.err(),
            };
            errors.insert(key.clone(), error);
        }

        let error = errors[&key].clone();
        devices.push(DeviceSummary::new(device, plugin, error, settings, &display.timezone)?);
    }

    let approvals: Vec<ApprovalSummary> = PluginApproval::query()
        .order_by(PluginApproval::plugin.asc())
        .get()
        .await?
        .into_iter()
        .map(|approval| ApprovalSummary {
            plugin: approval.plugin,
            permissions: approval.permissions,
        })
        .collect();

    let installed: Vec<InstalledSummary> = InstalledPlugin::query()
        .order_by(InstalledPlugin::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|plugin| InstalledSummary {
            name: plugin.name,
            version: plugin.version,
            commit: plugin.commit,
        })
        .collect();

    Ok(inertia::render(
        "Devices/Index",
        props! {
            devices,
            permission_requests => requests,
            approvals,
            installed,
            screen => json!({
                "width": screen::WIDTH,
                "height": screen::HEIGHT,
            }),
            plugins => plugins::names().await?,
            timezone => display.timezone.clone(),
            server_url => url::to("/"),
        },
    ))
}

fn seconds_since(time: Timestamp) -> i64 {
    laravel::now().timestamp().as_second() - time.as_second()
}
