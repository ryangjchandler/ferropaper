use std::io::Cursor;

use image::ImageFormat;
use laravel::config::Section;
use laravel::mail::{self, Attachment, Mailable, Message};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use laravel::view::{View, data, view};

use crate::config::display::Display;
use crate::http::handlers::{device_settings, timelines};
use crate::models::Device;

/// When to ask for a device to be charged, as a percentage, and when to count it as charged. Both are TRMNL's.
const LOW_BATTERY: i32 = 15;
const CHARGED: i32 = 50;
/// How late a device can be before it's reported missing.
const OFFLINE_AFTER_HOURS: i64 = 24;

pub struct LowBattery {
    pub device: String,
    pub percent: i32,
    pub url: String,
}

pub struct DeviceOffline {
    pub device: String,
    pub last_seen: String,
    pub url: String,
}

/// What a device was showing when someone asked for it with its button.
pub struct CurrentScreen {
    pub device: String,
    /// A PNG, the right way up.
    pub screen: Vec<u8>,
}

impl Mailable for LowBattery {
    fn build(&self) -> laravel::Result<Message> {
        let Self { device, percent, url } = self;

        Ok(message(view("mail.low-battery", data! { device, percent, url }))
            .subject(format!("{device} needs charging")))
    }
}

impl Mailable for DeviceOffline {
    fn build(&self) -> laravel::Result<Message> {
        let Self { device, last_seen, url } = self;

        Ok(message(view("mail.device-offline", data! { device, last_seen, url }))
            .subject(format!("{device} has stopped checking in")))
    }
}

impl Mailable for CurrentScreen {
    fn build(&self) -> laravel::Result<Message> {
        let Self { device, screen } = self;

        Ok(message(view("mail.current-screen", data! { device }))
            .subject(format!("From {device}"))
            .embed("screen", Attachment::from_bytes(screen.clone(), "screen.png")))
    }
}

/// An email with the logo that `mail.layout` shows.
fn message(view: View) -> Message {
    let logo = include_bytes!("../resources/images/mail-logo.png");

    Message::new()
        .view(view)
        .embed("logo", Attachment::from_bytes(logo.to_vec(), "logo.png"))
}

/// Ask for a device to be charged, waiting twice as long each time: one day, then two, then four.
pub async fn report_low_battery(display: &Display, device: &mut Device, now: Timestamp) -> laravel::Result<()> {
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
    let Some(address) = &display.alert_email else {
        return Ok(());
    };
    if percent >= LOW_BATTERY || device.is_charging == Some(true) || waits || !device.emails_low_battery {
        return Ok(());
    }

    update!(device {
        low_battery_emails: device.low_battery_emails + 1,
        low_battery_emailed_at: now,
    })
    .await?;

    mail::to(address).send_background(LowBattery {
        device: device.label().name,
        percent,
        url: route!(device_settings::show, &device.friendly_id)?.to_string(),
    })
}

/// Email what a device is showing.
pub fn send_screen(display: &Display, device: &Device) -> laravel::Result<()> {
    let (Some(address), Some(screen)) = (&display.alert_email, &device.last_image) else {
        return Ok(());
    };

    mail::to(address).send_background(CurrentScreen {
        device: device.label().name,
        screen: upright(screen, device.rotation)?,
    })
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
pub async fn report_offline(display: Section<Display>) -> laravel::Result<()> {
    let Some(address) = &display.alert_email else {
        return Ok(());
    };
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

        mail::to(address).send_background(DeviceOffline {
            device: device.label().name,
            last_seen: last_seen_at
                .in_tz(&display.timezone)?
                .strftime("%-d %B at %H:%M")
                .to_string(),
            url: route!(timelines::show, &device.friendly_id)?.to_string(),
        })?;
    }

    Ok(())
}
