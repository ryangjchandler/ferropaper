use laravel::http::Request;
use laravel::model::{HasMany, create, model, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil::Time};
use serde::{Deserialize, Serialize};

use crate::battery;
use crate::config::display::Display;
use crate::firmware::Firmware;
use crate::models::{Layout, Look, PlaylistItem, PlaylistSwitch, Slot};
use crate::schedule::Hours;
use crate::screen::Canvas;
use crate::special_function::SpecialFunction;
use crate::status_bar::{self, Readings, StatusBar};

/// The sides a panel can have, in pixels. Devices report their own, so this keeps a wrong one from using up memory.
const PANEL: std::ops::RangeInclusive<u32> = 100..=3000;

#[model]
pub struct Device {
    pub id: u64,
    pub mac_address: String,
    pub friendly_id: String,
    pub name: Option<String>,
    #[serde(skip)]
    pub api_key: String,
    pub model: Option<String>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    /// The size of its panel, for devices that report none or the wrong one.
    pub custom_width: Option<i32>,
    pub custom_height: Option<i32>,
    /// The filename of the last screen this device was sent.
    pub last_screen: Option<String>,
    #[serde(skip)]
    pub last_image: Option<Vec<u8>>,
    pub last_seen_at: Option<Timestamp>,
    pub battery_voltage: Option<f64>,
    pub battery_percent: Option<i32>,
    /// Unknown for devices that can't tell, such as the TRMNL OG.
    pub is_charging: Option<bool>,
    /// In dBm, where closer to zero is stronger.
    pub wifi_signal: Option<i32>,
    pub firmware_version: Option<String>,
    /// How many seconds it sleeps between check-ins, outside quiet hours.
    #[default]
    pub refresh_rate: i32,
    /// The saved playlist it's showing, if any. Changes to its playlist go there when it shows another.
    pub saved_playlist_id: Option<u64>,
    /// How many days a screen can stay the same before the playlist passes it over, or `None` to never do that.
    pub stale_after_days: Option<i32>,
    pub quiet_from: Option<Time>,
    pub quiet_until: Option<Time>,
    /// When it wakes, if it was told to sleep through quiet hours when it last checked in.
    pub asleep_until: Option<Timestamp>,
    /// What double-clicking its button does.
    #[default]
    pub special_function: SpecialFunction,
    /// The playlist item to show guests, or `None` to show them its ID.
    pub guest_item_id: Option<u64>,
    /// How long guest mode lasts.
    #[default]
    pub guest_minutes: i32,
    /// When guest mode ends, if it's on.
    pub guest_until: Option<Timestamp>,
    /// Whether it shows the same playlist item until someone presses its button.
    #[default]
    pub repeats_screen: bool,
    /// Whether to sleep until there's new data when only one item can be shown.
    #[default]
    pub waits_for_update: bool,
    #[default]
    pub shows_sleep_screen: bool,
    #[default]
    pub shows_low_battery_screen: bool,
    /// How far its screens are turned clockwise, in degrees: 0, 90, 180 or 270.
    #[default]
    pub rotation: i32,
    /// The grays to use, as bits for each pixel, or `None` for what suits the model.
    pub bit_depth: Option<i32>,
    #[default]
    pub text_scale: TextScale,
    #[default]
    pub is_dark: bool,
    /// Whether a press of its button gets black and white instead of grays, which the panel shows without flashing.
    #[default]
    pub is_quick_when_pressed: bool,
    /// Whether its screens have a status bar, unless one says otherwise.
    #[default]
    pub shows_status_bar: bool,
    /// What's in it, or `None` for the usual.
    pub status_bar: Option<StatusBar>,
    /// Whether to flash the whole panel for every image, which some panels need.
    #[default]
    pub always_refreshes_fully: bool,
    /// How the firmware drives the panel. Another profile can help a washed-out one.
    #[default]
    pub temperature_profile: TemperatureProfile,
    /// Whether it's offered new firmware from TRMNL.
    #[default]
    pub updates_firmware: bool,
    /// When it was last offered new firmware.
    pub firmware_offered_at: Option<Timestamp>,
    /// Whether to send an email when its battery runs low.
    #[default]
    pub emails_low_battery: bool,
    /// Whether to send an email when it stops checking in.
    #[default]
    pub emails_when_offline: bool,
    /// How many emails its battery has caused since it was last charged.
    #[default]
    pub low_battery_emails: i32,
    pub low_battery_emailed_at: Option<Timestamp>,
    /// When it was reported missing, until it checks in again.
    pub offline_emailed_at: Option<Timestamp>,
    /// When it should check in next, going by what it was told last time.
    pub due_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub playlist_items: HasMany<PlaylistItem>,
    #[has_many]
    pub playlist_switches: HasMany<PlaylistSwitch>,
}

/// How large plugins draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TextScale {
    Small,
    Regular,
    Large,
    ExtraLarge,
}

/// The firmware's names for how it drives a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TemperatureProfile {
    Default,
    A,
    B,
}

/// How pages refer to a device.
#[derive(Serialize)]
pub struct DeviceLabel {
    /// Its friendly ID.
    pub id: String,
    pub name: String,
}

impl Device {
    pub fn label(&self) -> DeviceLabel {
        DeviceLabel {
            id: self.friendly_id.clone(),
            name: self.name.clone().unwrap_or_else(|| self.friendly_id.clone()),
        }
    }

    /// Find the device that sent a setup request, registering it on first contact.
    pub async fn register(request: &Request) -> laravel::Result<Self> {
        let mac_address = mac_address(request).or_abort(422)?;

        let device = Self::first_or_create(
            Self::mac_address.eq(mac_address),
            create!(Device {
                friendly_id: laravel::str::random(6).to_uppercase(),
                api_key: laravel::str::random(40),
                ..
            }),
        )
        .await?;

        // Give a new device something to show...
        if device.last_seen_at.is_none() && device.playlist().await?.is_empty() {
            let plugin = laravel::config().section::<Display>().plugin.clone();
            device.add_to_playlist(Layout::Full, vec![Slot::new(plugin)]).await?;
        }

        Ok(device)
    }

    /// The items in its playlist, in order.
    pub async fn playlist(&self) -> laravel::Result<Vec<PlaylistItem>> {
        PlaylistItem::query()
            .filter(PlaylistItem::device_id.eq(self.id))
            .order_by(PlaylistItem::position.asc())
            .order_by(PlaylistItem::id.asc())
            .get()
            .await
    }

    /// Add an item to the end of its playlist. A new item shows at the next check-in.
    pub async fn add_to_playlist(&self, layout: Layout, slots: Vec<Slot>) -> laravel::Result<PlaylistItem> {
        let position = self.playlist().await?.last().map_or(1, |item| item.position + 1);

        create!(PlaylistItem {
            device_id: self.id,
            position: position,
            layout: layout,
            slots: slots,
            ..
        })
        .await
    }

    /// The image its panel needs for a playlist item, which can look different from the rest.
    pub fn canvas_for(&self, item: &PlaylistItem) -> Canvas {
        self.canvas_like(item.look.unwrap_or_default())
    }

    /// The image its panel needs for a screen that looks like this.
    pub fn canvas_like(&self, look: Look) -> Canvas {
        let has_bar = look.shows_status_bar.unwrap_or(self.shows_status_bar) && !self.widgets().is_empty();

        Canvas {
            bar_height: if has_bar { status_bar::HEIGHT } else { 0 },
            ..self.canvas_with(look)
        }
    }

    /// What's in its status bar.
    pub fn widgets(&self) -> StatusBar {
        self.status_bar.clone().unwrap_or_default()
    }

    /// What it last said about itself.
    pub fn readings(&self) -> Readings {
        Readings {
            battery: self.battery_percent,
            charging: self.is_charging,
            wifi: self.wifi_signal,
            updated: None,
        }
    }

    /// The image its panel needs.
    pub fn canvas(&self) -> Canvas {
        self.canvas_with(Look::default())
    }

    fn canvas_with(&self, look: Look) -> Canvas {
        let side = |side: Option<i32>| {
            side.and_then(|side| u32::try_from(side).ok())
                .filter(|side| PANEL.contains(side))
        };
        // Anything that doesn't say gets the size of a TRMNL OG...
        let (width, height) = side(self.custom_width)
            .zip(side(self.custom_height))
            .or_else(|| side(self.width).zip(side(self.height)))
            .unwrap_or((800, 480));
        // TRMNL draws 1040 pixels across an X, and other large panels are about as dense...
        let density = (width.max(height) as f32 / 1040.0).max(1.0);
        let size = match look.text_scale.unwrap_or(self.text_scale) {
            TextScale::Small => 0.85,
            TextScale::Regular => 1.0,
            TextScale::Large => 1.15,
            TextScale::ExtraLarge => 1.3,
        };

        Canvas {
            width,
            height,
            scale: density * size,
            rotation: self.rotation as u16,
            bit_depth: look
                .bit_depth
                .or(self.bit_depth)
                .unwrap_or(if self.model.as_deref() == Some("x") { 4 } else { 1 }) as u8,
            is_inverted: look.is_dark.unwrap_or(self.is_dark),
            bar_height: 0,
        }
    }

    /// The bits for each pixel that its panel can show. The firmware can't draw sixteen grays on an OG.
    pub fn bit_depths(&self) -> &'static [i32] {
        match self.model.as_deref() {
            Some("x" | "m5_papers3" | "lilygo_t5pro" | "reterminal_e1003") => &[1, 2, 4],
            _ => &[1, 2],
        }
    }

    /// Newer firmware to offer it now, if there is any.
    ///
    /// The firmware installs whatever it's offered without comparing versions, so an update that doesn't take would
    /// repeat for ever if this didn't wait a day in between.
    pub async fn firmware_to_offer(&self, now: Timestamp) -> laravel::Result<Option<Firmware>> {
        let waits = self
            .firmware_offered_at
            .is_some_and(|offered_at| now.as_second() - offered_at.as_second() < 24 * 60 * 60);
        let (Some(model), Some(installed)) = (&self.model, &self.firmware_version) else {
            return Ok(None);
        };
        if !self.updates_firmware || waits || self.has_low_battery() {
            return Ok(None);
        }

        Ok(Firmware::latest(model)
            .await?
            .filter(|latest| latest.is_newer_than(installed)))
    }

    /// Find the registered device that sent a request, checking its API key.
    pub async fn authenticate(request: &Request) -> laravel::Result<Self> {
        let mac_address = mac_address(request).or_abort(401)?;
        let device = Self::query()
            .filter(Self::mac_address.eq(mac_address))
            .first()
            .await?
            .or_abort(401)?;

        // MySQL compares strings without case, so check the key here...
        if request.header("access-token") != Some(device.api_key.as_str()) {
            laravel::abort!(401);
        }

        Ok(device)
    }

    pub fn quiet_hours(&self) -> Option<Hours> {
        Some(Hours {
            from: self.quiet_from?,
            until: self.quiet_until?,
        })
    }

    /// Whether it's about to run out, by the limits TRMNL uses. An OG can't tell when it's charging, but its voltage
    /// rises when it is.
    pub fn has_low_battery(&self) -> bool {
        let limit = match self.model.as_deref() {
            Some("x") => 3,
            Some("og" | "og_gen2") => 7,
            _ => 10,
        };

        self.battery_percent.is_some_and(|percent| percent < limit) && self.is_charging != Some(true)
    }

    /// Record the image it's about to be sent and when it will wake.
    pub async fn send(
        &mut self,
        image: Option<Vec<u8>>,
        asleep_until: Option<Timestamp>,
        due_at: Timestamp,
    ) -> laravel::Result<()> {
        // A device skips downloading a filename it already has, so only a new image gets a new name. The firmware
        // keeps 31 characters, which must end in a ten-digit timestamp...
        let screen = match &self.last_screen {
            Some(screen) if self.last_image == image => screen.clone(),
            _ => format!("screen-{}-{}", self.friendly_id, laravel::now().timestamp().as_second()),
        };

        update!(self {
            last_screen: screen,
            last_image: image,
            asleep_until: asleep_until,
            due_at: due_at,
        })
        .await
    }

    /// Record what the device reported about itself.
    pub async fn check_in(&mut self, request: &Request) -> laravel::Result<()> {
        // The firmware sends zero or less for a reading it couldn't take, and zero for an unknown signal...
        let battery_voltage = number(request, "battery-voltage").filter(|voltage| *voltage > 0.0);
        let battery_percent = number(request, "percent-charged")
            .filter(|percent| (0.0..=100.0).contains(percent))
            .map(|percent| percent.round() as i32)
            .or_else(|| battery_voltage.map(battery::estimate_percent));

        update!(self {
            model: request.header("model").map(str::to_owned),
            width: request.header("width").and_then(|width| width.parse::<i32>().ok()),
            height: request.header("height").and_then(|height| height.parse::<i32>().ok()),
            battery_voltage: battery_voltage,
            battery_percent: battery_percent,
            is_charging: request.header("battery-charging").map(|charging| charging == "1"),
            wifi_signal: number(request, "rssi")
                .filter(|signal| *signal < 0.0)
                .map(|signal| signal as i32),
            firmware_version: request.header("fw-version").map(str::to_owned),
            last_seen_at: laravel::now(),
            offline_emailed_at: None,
        })
        .await
    }
}

fn number(request: &Request, header: &str) -> Option<f64> {
    request
        .header(header)?
        .parse()
        .ok()
        .filter(|number: &f64| number.is_finite())
}

fn mac_address(request: &Request) -> Option<String> {
    let id = request.header("id")?;
    let octets: Vec<&str> = id.split(':').collect();
    let is_valid = octets.len() == 6
        && octets
            .iter()
            .all(|octet| octet.len() == 2 && octet.bytes().all(|byte| byte.is_ascii_hexdigit()));

    is_valid.then(|| id.to_uppercase())
}
