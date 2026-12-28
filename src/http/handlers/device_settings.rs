use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::config::display::Display;
use crate::models::Device;

pub async fn show(device: Device, display: Section<Display>) -> Page {
    let time = |time: laravel::time::civil::Time| time.strftime("%H:%M").to_string();

    inertia::render(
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
            }),
            timezone => display.timezone.clone(),
        },
    )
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
