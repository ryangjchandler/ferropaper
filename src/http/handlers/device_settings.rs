use std::collections::HashMap;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Value, json};

use crate::config::display::Display;
use crate::firmware::Firmware;
use crate::models::{Device, Slot, TemperatureProfile, TextScale, Webhook};
use crate::playlist::Problem;
use crate::plugins::{self, PermissionRequest, SettingSummary};
use crate::screen::Canvas;
use crate::special_function::SpecialFunction;
use crate::status_bar::{Readings, StatusBar};

/// What a device's status bar looks like now.
#[derive(Serialize)]
struct BarPreview {
    /// A data URL.
    image: String,
    problems: Vec<Problem>,
}

/// A widget in the status bar.
#[derive(Serialize)]
struct WidgetSummary {
    plugin: String,
    /// Missing when the plugin can't be read.
    settings: Option<Vec<SettingSummary>>,
}

pub async fn show(device: Device, display: Section<Display>) -> laravel::Result<Page> {
    let time = |time: laravel::time::civil::Time| time.strftime("%H:%M").to_string();
    let items: Vec<Value> = device
        .playlist()
        .await?
        .iter()
        .map(|item| json!({ "id": item.id, "title": item.title() }))
        .collect();

    let model = device.model.as_deref().unwrap_or_default();
    let firmware = if Firmware::exists_for(model) {
        let latest = if device.updates_firmware {
            Firmware::latest(model).await?
        } else {
            None
        };
        let is_behind = latest
            .as_ref()
            .zip(device.firmware_version.as_ref())
            .is_some_and(|(latest, installed)| latest.is_newer_than(installed));

        Some(json!({
            "installed": device.firmware_version,
            "latest": latest.map(|latest| latest.version),
            "is_behind": is_behind,
            "was_offered": device.firmware_offered_at.is_some(),
        }))
    } else {
        None
    };

    let bar = device.widgets();
    let (_, widgets) = plugins::by_use().await?;
    let mut requests: HashMap<String, PermissionRequest> = HashMap::new();
    for Slot { plugin, .. } in bar.widgets() {
        if let Some(request) = plugins::permission_request(plugin).await? {
            requests.insert(plugin.clone(), request);
        }
    }
    let left = summarize(&bar.left).await?;
    let right = summarize(&bar.right).await?;
    let preview = preview_bar(bar, device.readings(), device.canvas());

    Ok(inertia::render(
        "Devices/Settings",
        props! {
            device => device.label(),
            settings => json!({
                "name": device.name,
                "refresh_rate": device.refresh_rate,
                "quiet_hours": device.quiet_hours().map(|hours| json!({
                    "from": time(hours.from),
                    "until": time(hours.until),
                })),
                "shows_sleep_screen": device.shows_sleep_screen,
                "shows_low_battery_screen": device.shows_low_battery_screen,
                "waits_for_update": device.waits_for_update,
                "special_function": device.special_function,
                "guest_item_id": device.guest_item_id,
                "guest_minutes": device.guest_minutes,
                "rotation": device.rotation,
                "custom_size": device.custom_width.zip(device.custom_height),
                "reported_size": device.width.zip(device.height),
                "bit_depth": device.canvas().bit_depth,
                "text_scale": device.text_scale,
                "is_dark": device.is_dark,
                "is_quick_when_pressed": device.is_quick_when_pressed,
                "shows_status_bar": device.shows_status_bar,
                "always_refreshes_fully": device.always_refreshes_fully,
                "temperature_profile": device.temperature_profile,
                "updates_firmware": device.updates_firmware,
                "emails_low_battery": device.emails_low_battery,
                "emails_when_offline": device.emails_when_offline,
            }),
            status_bar => json!({ "left": left, "right": right }),
            widgets,
            permission_requests => requests,
            // A widget can fetch data, so this can take a while...
            bar_preview => inertia::defer(async move || preview.await),
            bit_depths => device.bit_depths(),
            firmware,
            items,
            timezone => display.timezone.clone(),
            can_email => display.alert_email.is_some(),
        },
    ))
}

async fn summarize(widgets: &[Slot]) -> laravel::Result<Vec<WidgetSummary>> {
    let mut summaries = Vec::new();
    for Slot { plugin, choices, .. } in widgets {
        summaries.push(WidgetSummary {
            plugin: plugin.clone(),
            settings: plugins::settings(plugin)
                .await?
                .map(|settings| settings.summarize(choices)),
        });
    }

    Ok(summaries)
}

async fn preview_bar(bar: StatusBar, readings: Readings, canvas: Canvas) -> laravel::Result<BarPreview> {
    let (image, problems) = bar.preview(&readings, canvas).await?;

    Ok(BarPreview {
        image: format!("data:image/png;base64,{}", BASE64_STANDARD.encode(image)),
        problems,
    })
}

/// The settings to change. Those that are missing stay as they are.
#[laravel::input]
#[validate(anyone)]
pub struct UpdateSettings {
    shows_sleep_screen: Option<bool>,
    shows_low_battery_screen: Option<bool>,
    waits_for_update: Option<bool>,
    repeats_screen: Option<bool>,
    special_function: Option<SpecialFunction>,
    guest_item_id: Option<u64>,
    #[validate(between(5, 1_440))]
    guest_minutes: Option<i32>,
    #[validate(one_of(["0", "90", "180", "270"]))]
    rotation: Option<i32>,
    bit_depth: Option<i32>,
    text_scale: Option<TextScale>,
    is_dark: Option<bool>,
    is_quick_when_pressed: Option<bool>,
    shows_status_bar: Option<bool>,
    always_refreshes_fully: Option<bool>,
    temperature_profile: Option<TemperatureProfile>,
    updates_firmware: Option<bool>,
    emails_low_battery: Option<bool>,
    emails_when_offline: Option<bool>,
}

pub async fn update(mut device: Device, Valid(form): Valid<UpdateSettings>) -> laravel::Result<Redirect> {
    if let Some(id) = form.guest_item_id
        && !device.playlist().await?.iter().any(|item| item.id == id)
    {
        invalid!(guest_item_id => "Choose a screen from this device's playlist.");
    }

    if form
        .bit_depth
        .is_some_and(|depth| !device.bit_depths().contains(&depth))
    {
        invalid!(bit_depth => "This device can't show that many grays.");
    }

    update!(device {
        shows_sleep_screen: form.shows_sleep_screen.unwrap_or(device.shows_sleep_screen),
        shows_low_battery_screen: form.shows_low_battery_screen.unwrap_or(device.shows_low_battery_screen),
        waits_for_update: form.waits_for_update.unwrap_or(device.waits_for_update),
        repeats_screen: form.repeats_screen.unwrap_or(device.repeats_screen),
        special_function: form.special_function.unwrap_or(device.special_function),
        guest_item_id: form.guest_item_id.or(device.guest_item_id),
        guest_minutes: form.guest_minutes.unwrap_or(device.guest_minutes),
        rotation: form.rotation.unwrap_or(device.rotation),
        bit_depth: form.bit_depth.or(device.bit_depth),
        text_scale: form.text_scale.unwrap_or(device.text_scale),
        is_dark: form.is_dark.unwrap_or(device.is_dark),
        is_quick_when_pressed: form.is_quick_when_pressed.unwrap_or(device.is_quick_when_pressed),
        shows_status_bar: form.shows_status_bar.unwrap_or(device.shows_status_bar),
        always_refreshes_fully: form.always_refreshes_fully.unwrap_or(device.always_refreshes_fully),
        temperature_profile: form.temperature_profile.unwrap_or(device.temperature_profile),
        updates_firmware: form.updates_firmware.unwrap_or(device.updates_firmware),
        emails_low_battery: form.emails_low_battery.unwrap_or(device.emails_low_battery),
        emails_when_offline: form.emails_when_offline.unwrap_or(device.emails_when_offline),
    })
    .await?;

    Ok(Redirect::back())
}

/// Forget a device, with its playlist and history.
pub async fn destroy(device: Device) -> laravel::Result<Redirect> {
    device.delete().await?;
    Webhook::prune().await?;

    Ok(Redirect::to("/"))
}

#[laravel::input(fills = Device)]
#[validate(anyone)]
pub struct UpdateName {
    #[validate(max_length(40))]
    name: Option<String>,
}

pub async fn update_name(mut device: Device, Valid(form): Valid<UpdateName>) -> laravel::Result<Redirect> {
    update!(device { ..form }).await?;

    Ok(Redirect::back())
}

/// The size of its panel, or nothing to go by what it reports.
#[laravel::input(fills = Device)]
#[validate(anyone)]
pub struct UpdateSize {
    #[validate(between(100, 3_000), label = "width")]
    custom_width: Option<i32>,
    #[validate(between(100, 3_000), label = "height")]
    custom_height: Option<i32>,
}

pub async fn update_size(mut device: Device, Valid(form): Valid<UpdateSize>) -> laravel::Result<Redirect> {
    if form.custom_width.is_some() != form.custom_height.is_some() {
        invalid!(custom_height => "Enter both a width and a height, or neither.");
    }

    update!(device { ..form }).await?;

    Ok(Redirect::back())
}
