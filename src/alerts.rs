use std::io::Cursor;

use image::ImageFormat;
use laravel::config::Section;
use laravel::mail::{Attachment, Message};
use laravel::model::update;
use laravel::notification::{self, Notification};
use laravel::prelude::*;
use laravel::task;
use laravel::time::{Timestamp, ToSpan};
use laravel::view::{View, data, view};
use laravel_rust_ntfy::{self as ntfy, Ntfy, NtfyMessage};
use url::Url;

use crate::config::alerts::Alerts;
use crate::config::display::Display;
use crate::http::handlers::{device_settings, timelines};
use crate::models::Device;

/// When to ask for a device to be charged, as a percentage, and when to count it as charged. Both are TRMNL's.
const LOW_BATTERY: i32 = 15;
const CHARGED: i32 = 50;
/// How late a device can be before it's reported missing.
const OFFLINE_AFTER_HOURS: i64 = 24;

#[derive(Clone)]
pub struct LowBattery {
    pub device: String,
    pub percent: i32,
    pub url: String,
}

#[derive(Clone)]
pub struct DeviceOffline {
    pub device: String,
    pub last_seen: String,
    pub url: String,
}

/// What a device was showing when someone asked for it with its button.
#[derive(Clone)]
pub struct CurrentScreen {
    pub device: String,
    /// A PNG, the right way up.
    pub screen: Vec<u8>,
}

#[laravel::notification]
impl LowBattery {
    fn mail(&self, _: &Alerts) -> Message {
        let Self { device, percent, url } = self;

        email(view("mail.low-battery", data! { device, percent, url })).subject(format!("{device} needs charging"))
    }

    #[via(Ntfy)]
    fn ntfy(&self, _: &Alerts) -> NtfyMessage {
        let Self { device, percent, url } = self;

        NtfyMessage::new(format!(
            "Its battery is at {percent}%. Plug it in soon to keep it running."
        ))
        .title(format!("{device} needs charging"))
        .tag("battery")
        .click(url)
    }
}

#[laravel::notification]
impl DeviceOffline {
    fn mail(&self, _: &Alerts) -> Message {
        let Self { device, last_seen, url } = self;

        email(view("mail.device-offline", data! { device, last_seen, url }))
            .subject(format!("{device} has stopped checking in"))
    }

    #[via(Ntfy)]
    fn ntfy(&self, _: &Alerts) -> NtfyMessage {
        let Self { device, last_seen, url } = self;

        NtfyMessage::new(format!(
            "It was last seen on {last_seen}. Press its button to make it try again. If nothing happens, charge it first."
        ))
        .title(format!("{device} has stopped checking in"))
        .tag("warning")
        .click(url)
    }
}

#[laravel::notification]
impl CurrentScreen {
    fn mail(&self, _: &Alerts) -> Message {
        let Self { device, screen } = self;

        email(view("mail.current-screen", data! { device }))
            .subject(format!("From {device}"))
            .embed("screen", Attachment::from_bytes(screen.clone(), "screen.png"))
    }

    #[via(Ntfy)]
    fn ntfy(&self, _: &Alerts) -> NtfyMessage {
        let Self { device, screen } = self;

        NtfyMessage::new("Someone asked for this with the button.")
            .title(format!("From {device}"))
            .attach(ntfy::Attachment::file("screen.png", screen.clone()))
    }
}

/// An email with the logo that `mail.layout` shows.
fn email(view: View) -> Message {
    let logo = include_bytes!("../resources/images/mail-logo.png");

    Message::new()
        .view(view)
        .embed("logo", Attachment::from_bytes(logo.to_vec(), "logo.png"))
}

/// Send an alert without waiting for it. Email and ntfy go separately, so that one can fail without the other.
fn send<T: Notification<Alerts> + Clone>(alerts: &Alerts, alert: T) -> laravel::Result<()> {
    let by_email = Alerts {
        ntfy_topic: None,
        ..alerts.clone()
    };
    let by_ntfy = Alerts {
        email: None,
        ..alerts.clone()
    };

    for alerts in [by_email, by_ntfy] {
        let alert = alert.clone();

        task::background(async move { notification::to(&alerts).send(alert).await })?;
    }

    Ok(())
}

/// A page's address for someone who isn't on the device's network, which a URL made in its request would be for.
fn public_url(url: &str) -> laravel::Result<String> {
    let path = Url::parse(url)?.path().to_owned();

    Ok(format!("{}{path}", laravel::config().app.url.trim_end_matches('/')))
}

/// Ask for a device to be charged, waiting twice as long each time: one day, then two, then four.
pub async fn report_low_battery(alerts: &Alerts, device: &mut Device, now: Timestamp) -> laravel::Result<()> {
    let Some(percent) = device.battery_percent else {
        return Ok(());
    };
    if percent >= CHARGED && device.low_battery_emails > 0 {
        update!(device {
            low_battery_emails: 0,
            low_battery_emailed_at: None,
        })
        .await?;
    }

    let days = 1_i64 << (device.low_battery_emails - 1).clamp(0, 10);
    let waits = device
        .low_battery_emailed_at
        .is_some_and(|emailed_at| now.as_second() - emailed_at.as_second() < days * 24 * 60 * 60);
    if !alerts.are_on() {
        return Ok(());
    }
    if percent >= LOW_BATTERY || device.is_charging == Some(true) || waits || !device.emails_low_battery {
        return Ok(());
    }

    update!(device {
        low_battery_emails: device.low_battery_emails + 1,
        low_battery_emailed_at: now,
    })
    .await?;

    send(
        alerts,
        LowBattery {
            device: device.label().name,
            percent,
            url: public_url(&route!(device_settings::show, &device.friendly_id)?)?,
        },
    )
}

/// Send what a device is showing.
pub fn send_screen(alerts: &Alerts, device: &Device) -> laravel::Result<()> {
    let Some(screen) = device.last_image.as_ref().filter(|_| alerts.are_on()) else {
        return Ok(());
    };

    send(
        alerts,
        CurrentScreen {
            device: device.label().name,
            screen: upright(screen, device.rotation)?,
        },
    )
}

/// Undo how a screen was turned to suit how its device hangs.
fn upright(screen: &[u8], rotation: i32) -> laravel::Result<Vec<u8>> {
    if rotation == 0 {
        return Ok(screen.to_vec());
    }

    let screen = image::load_from_memory(screen)?;
    let screen = match rotation {
        90 => screen.rotate270(),
        180 => screen.rotate180(),
        _ => screen.rotate90(),
    };
    let mut bytes = Cursor::new(Vec::new());
    screen.write_to(&mut bytes, ImageFormat::Png)?;

    Ok(bytes.into_inner())
}

/// Report the devices that should have checked in by now, once each until they come back.
pub async fn report_offline(alerts: Section<Alerts>, display: Section<Display>) -> laravel::Result<()> {
    if !alerts.are_on() {
        return Ok(());
    }
    let now = laravel::now().timestamp();
    let missing = Device::emails_when_offline.eq(true)
        & Device::offline_emailed_at.is_null()
        & Device::due_at.lt(now.checked_sub(OFFLINE_AFTER_HOURS.hours())?);

    for device in Device::query().filter(missing).get().await? {
        // Another server may be reporting it too...
        let claimed = update!(Device::query().filter(Device::id.eq(device.id) & Device::offline_emailed_at.is_null()) {
            offline_emailed_at: now,
        })
        .await?;
        let Some(last_seen_at) = device.last_seen_at.filter(|_| claimed == 1) else {
            continue;
        };

        send(
            &alerts,
            DeviceOffline {
                device: device.label().name,
                last_seen: last_seen_at
                    .in_tz(&display.timezone)?
                    .strftime("%-d %B at %H:%M")
                    .to_string(),
                url: public_url(&route!(timelines::show, &device.friendly_id)?)?,
            },
        )?;
    }

    Ok(())
}
