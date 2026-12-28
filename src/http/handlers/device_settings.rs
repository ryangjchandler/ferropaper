use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::config::display::Display;
use crate::models::Device;
use crate::special_function::SpecialFunction;

pub async fn show(device: Device, display: Section<Display>) -> laravel::Result<Page> {
    let time = |time: laravel::time::civil::Time| time.strftime("%H:%M").to_string();
    let items: Vec<Value> = device
        .playlist()
        .await?
        .iter()
        .map(|item| json!({ "id": item.id, "title": item.title() }))
        .collect();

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
            }),
            items,
            timezone => display.timezone.clone(),
        },
    ))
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
}

pub async fn update(mut device: Device, Valid(form): Valid<UpdateSettings>) -> laravel::Result<Redirect> {
    if let Some(id) = form.guest_item_id
        && !device.playlist().await?.iter().any(|item| item.id == id)
    {
        invalid!(guest_item_id => "Choose a screen from this device's playlist.");
    }

    update!(device {
        shows_sleep_screen: form.shows_sleep_screen.unwrap_or(device.shows_sleep_screen),
        shows_low_battery_screen: form.shows_low_battery_screen.unwrap_or(device.shows_low_battery_screen),
        waits_for_update: form.waits_for_update.unwrap_or(device.waits_for_update),
        repeats_screen: form.repeats_screen.unwrap_or(device.repeats_screen),
        special_function: form.special_function.unwrap_or(device.special_function),
        guest_item_id: form.guest_item_id.or(device.guest_item_id),
        guest_minutes: form.guest_minutes.unwrap_or(device.guest_minutes),
    })
    .await?;

    Ok(Redirect::back())
}

/// Forget a device, with its playlist and history.
pub async fn destroy(device: Device) -> laravel::Result<Redirect> {
    device.delete().await?;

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
