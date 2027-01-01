use laravel::config::Section;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

use crate::alerts;
use crate::config::alerts::Alerts;
use crate::config::display::Display;
use crate::http::handlers::screens;
use crate::models::{CheckIn, Device, LogEntry, LogSource, PlaylistItem, PlaylistSwitch};
use crate::playlist::{self, PassedOver};
use crate::schedule::Schedule;
use crate::screen::Canvas;
use crate::special_function::SpecialFunction;

/// How long to keep a device's check-ins.
const HISTORY_DAYS: i64 = 30;
/// How long the sleep function lasts.
const SLEEP_HOURS: i64 = 8;
/// From this refresh rate on, in seconds, the firmware flashes the panel for black and white screens too.
const FLASHES_FROM: i32 = 30 * 60;
/// The longest to wait for a plugin's new data, in seconds.
const MAX_WAIT: i64 = 2 * 60 * 60;

/// What to send a device.
struct Screen {
    title: String,
    /// `None` to keep what it's showing.
    image: Option<Vec<u8>>,
    item_id: Option<u64>,
    /// How many seconds to show it, unless something else decides.
    duration: Option<i32>,
    /// When it could show something new, if it's the only item that can be shown.
    refreshes_at: Option<Timestamp>,
    passed_over: Vec<PassedOver>,
}

impl Screen {
    fn new(title: impl Into<String>, image: Option<Vec<u8>>) -> Self {
        Self {
            title: title.into(),
            image,
            item_id: None,
            duration: None,
            refreshes_at: None,
            passed_over: Vec::new(),
        }
    }

    async fn notice(canvas: Canvas, title: &str, message: &str) -> laravel::Result<Self> {
        Ok(Self::new(title, Some(playlist::notice(canvas, title, message).await?)))
    }
}

pub async fn show(
    display: Section<Display>,
    alerts: Section<Alerts>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let mut device = Device::authenticate(&request).await?;
    let now = laravel::now().timestamp();
    let timezone = display.timezone.as_str();
    let function = SpecialFunction::requested(&request, &device);
    // Otherwise someone is there, having pressed its button or turned it on...
    let woke_on_time = request.header("update-source").is_none_or(|source| source == "timer");

    device.check_in(&request).await?;
    PlaylistSwitch::run_due(&mut device, now, timezone).await?;
    alerts::report_low_battery(&alerts, &mut device, now).await?;
    match function {
        SpecialFunction::GuestMode => {
            // Using it again ends it early...
            let until = match device.guest_until.filter(|until| *until > now) {
                Some(_) => None,
                None => Some(now.checked_add(i64::from(device.guest_minutes).minutes())?),
            };
            update!(device { guest_until: until }).await?;
        }
        SpecialFunction::ToggleHold => {
            let repeats_screen = !device.repeats_screen;
            update!(device {
                repeats_screen: repeats_screen
            })
            .await?;
        }
        _ => {}
    }

    let guest_until = device.guest_until.filter(|until| *until > now);
    let quiet_until = match device.quiet_hours() {
        Some(quiet_hours) => Schedule::daily(quiet_hours).end_after(now, timezone)?,
        None => None,
    };
    let canvas = device.canvas();

    let screen = match function {
        SpecialFunction::Sleep => Screen::new("Asleep", None),
        SpecialFunction::AddWifi => Screen::new("Wi-Fi setup", None),
        SpecialFunction::SendToMe => Screen::new("The same screen", None),
        SpecialFunction::Identify => identify(&device).await?,
        _ if device.shows_low_battery_screen && device.has_low_battery() => {
            Screen::notice(canvas, "Low battery", "Charge this device soon to keep it running.").await?
        }
        _ if guest_until.is_some() => guest_screen(&device, woke_on_time).await?,
        _ => match quiet_until {
            Some(until) if woke_on_time && device.shows_sleep_screen => {
                let message = format!("Back at {}.", until.in_tz(timezone)?.strftime("%H:%M"));

                Screen::notice(canvas, "Asleep", &message).await?
            }
            _ => playlist_screen(&device, function, woke_on_time, now, timezone).await?,
        },
    };

    let asleep_until = if function == SpecialFunction::Sleep {
        Some(now.checked_add(SLEEP_HOURS.hours())?)
    } else {
        quiet_until
    };
    let refresh_rate = if let Some(end) = asleep_until.or(guest_until) {
        // A device's clock drifts, so it can wake just before quiet hours end. Don't send it back for a few seconds...
        (end.as_second() - now.as_second()).max(60) as i32
    } else {
        let refresh_rate = screen.duration.unwrap_or(device.refresh_rate);

        match screen.refreshes_at {
            Some(refreshes_at) => {
                let wait = (refreshes_at.as_second() - now.as_second()).min(MAX_WAIT) as i32;

                refresh_rate.max(wait)
            }
            None => refresh_rate,
        }
    };
    let refresh_rate = if device.is_quick_when_pressed && !woke_on_time && refresh_rate == FLASHES_FROM {
        FLASHES_FROM - 1
    } else {
        refresh_rate
    };
    let sleeps_for = request
        .header("refresh-rate")
        .and_then(|rate| rate.parse::<i32>().ok())
        .filter(|rate| *rate > 0 && function.keeps_refresh_rate())
        .unwrap_or(refresh_rate);
    let due_at = now.checked_add(i64::from(sleeps_for).seconds())?;

    let firmware = if function == SpecialFunction::None {
        device.firmware_to_offer(now).await?
    } else {
        None
    };
    if let Some(firmware) = &firmware {
        update!(device {
            firmware_offered_at: now
        })
        .await?;
        LogEntry::record(
            device.id,
            LogSource::Device,
            format!("Offered firmware {}", firmware.version),
            json!({ "installed": device.firmware_version }),
        )
        .await?;
    }

    let image = screen.image.or_else(|| device.last_image.clone());
    device.send(image, asleep_until, due_at).await?;
    create!(CheckIn {
        device_id: device.id,
        playlist_item_id: screen.item_id,
        screen: screen.title,
        trigger: request.header("update-source").map(str::to_owned),
        special_function: function,
        passed_over: screen.passed_over,
        refresh_rate: sleeps_for,
        battery_percent: device.battery_percent,
        wifi_signal: device.wifi_signal,
        created_at: now,
    })
    .await?;
    CheckIn::query()
        .filter(
            CheckIn::device_id.eq(device.id) & CheckIn::created_at.lt(now.checked_sub((HISTORY_DAYS * 24).hours())?),
        )
        .delete()
        .await?;

    if function == SpecialFunction::SendToMe {
        alerts::send_screen(&alerts, &device)?;

        // The firmware goes back to what it was showing, and expects nothing else...
        return Ok(Json(json!({ "status": 0, "action": function.action() })));
    }

    let filename = device.last_screen.as_deref().unwrap_or_default();

    Ok(Json(json!({
        "status": 0,
        "action": function.action(),
        "image_url": route!(screens::show, filename)?,
        "filename": filename,
        "refresh_rate": refresh_rate,
        "reset_firmware": false,
        "update_firmware": firmware.is_some(),
        "firmware_url": firmware.map(|firmware| firmware.url),
        "maximum_compatibility": device.always_refreshes_fully,
        "temperature_profile": device.temperature_profile,
        // The device forgets which function it was assigned unless every answer repeats it...
        "special_function": device.special_function.assigned(),
    })))
}

/// What a device is showing, without moving its playlist on. Browser extensions and other mirrors ask for this with
/// only an API key.
pub async fn current(request: Request) -> laravel::Result<Json<Value>> {
    let api_key = request.header("access-token").or_abort(401)?;
    let device = Device::query()
        .filter(Device::api_key.eq(api_key))
        .first()
        .await?
        // MySQL compares strings without case, so check the key here...
        .filter(|device| device.api_key == api_key)
        .or_abort(401)?;

    Ok(Json(match device.last_screen {
        Some(filename) => json!({
            "status": 200,
            "image_url": route!(screens::show, filename.as_str())?,
            "filename": filename,
            "refresh_rate": device.refresh_rate,
            "rendered_at": device.last_seen_at,
        }),
        None => json!({ "status": 404, "message": "No screen currently being displayed" }),
    }))
}

async fn identify(device: &Device) -> laravel::Result<Screen> {
    let message = match &device.name {
        Some(name) => format!("This is {name}, in Ferropaper."),
        None => "Look for this ID in Ferropaper.".to_owned(),
    };

    Screen::notice(device.canvas(), &device.friendly_id, &message).await
}

/// The image to draw for an item. Someone who pressed the button is waiting for it, so theirs can be quicker to show. The
/// next one on time is smooth again, and clears what quick ones leave on the panel.
fn canvas_for(device: &Device, item: &PlaylistItem, woke_on_time: bool) -> Canvas {
    let canvas = device.canvas_for(item);
    if woke_on_time || !device.is_quick_when_pressed {
        return canvas;
    }

    Canvas { bit_depth: 1, ..canvas }
}

/// The screen chosen for guests, whenever it's scheduled. It never falls back to anything private.
async fn guest_screen(device: &Device, woke_on_time: bool) -> laravel::Result<Screen> {
    let items = device.playlist().await?;
    if let Some(item) = items.iter().find(|item| Some(item.id) == device.guest_item_id)
        && let Some(image) = item
            .draw(device, canvas_for(device, item, woke_on_time), 1)
            .await?
            .image
    {
        return Ok(Screen {
            item_id: Some(item.id),
            ..Screen::new(item.title(), Some(image))
        });
    }

    identify(device).await
}

/// The next screen from the playlist.
async fn playlist_screen(
    device: &Device,
    function: SpecialFunction,
    woke_on_time: bool,
    now: Timestamp,
    timezone: &str,
) -> laravel::Result<Screen> {
    let canvas = device.canvas();
    let mut items = device.playlist().await?;
    let absences = playlist::absences(&items, now, timezone)?;
    let is_alone = absences.iter().filter(|absence| absence.is_none()).count() == 1;
    let last_shown = playlist::last_shown(&items);

    let start = match function {
        SpecialFunction::RestartPlaylist => Some(0),
        SpecialFunction::Rewind => playlist::previously_shown(&items).or(last_shown),
        SpecialFunction::NextPage => last_shown,
        SpecialFunction::ToggleHold if device.repeats_screen => last_shown,
        SpecialFunction::None if device.repeats_screen && woke_on_time => last_shown,
        _ => None,
    };
    let turns = match start {
        Some(index) => playlist::turns_from(index, items.len()),
        None => {
            let is_new: Vec<bool> = items.iter().map(|item| item.shown_at.is_none()).collect();

            playlist::turns(&is_new, last_shown)
        }
    };

    let mut passed_over = Vec::new();
    let mut has_failed = false;
    for index in turns {
        if absences[index].is_some() {
            continue;
        }

        let item = &mut items[index];
        let canvas = canvas_for(device, item, woke_on_time);
        let turns_page = function == SpecialFunction::NextPage && Some(index) == last_shown;
        let mut page = if turns_page { item.page + 1 } else { 1 };
        let mut drawn = item.draw(device, canvas, page as u32).await?;
        if !drawn.has_page {
            // After the last page comes the first...
            page = 1;
            drawn = item.draw(device, canvas, 1).await?;
        }
        for (_, problem) in drawn.problems.iter().filter(|(_, problem)| !problem.is_skip) {
            tracing::error!(plugin = problem.plugin, message = problem.message, "a plugin failed");
            LogEntry::record(
                device.id,
                LogSource::Plugin,
                problem.message.clone(),
                json!({ "plugin": problem.plugin, "screen": item.title() }),
            )
            .await?;
        }

        let reason = match drawn.image {
            Some(_) if !turns_page && item.is_stale(&drawn.fingerprint, device.stale_after_days).await? => {
                "Its screen hasn't changed for a while".to_owned()
            }
            Some(image) => {
                update!(item {
                    shown_at: now,
                    page: page
                })
                .await?;

                return Ok(Screen {
                    title: match page {
                        1 => item.title(),
                        page => format!("{}, page {page}", item.title()),
                    },
                    image: Some(image),
                    item_id: Some(item.id),
                    duration: item.duration,
                    refreshes_at: drawn.refreshes_at.filter(|_| device.waits_for_update && is_alone),
                    passed_over,
                });
            }
            None => {
                has_failed |= drawn.problems.iter().any(|(_, problem)| !problem.is_skip);
                drawn
                    .problems
                    .into_iter()
                    .next()
                    .map_or_else(String::new, |(_, problem)| problem.message)
            }
        };
        passed_over.push(PassedOver {
            screen: item.title(),
            reason,
        });
    }

    let screen = if has_failed && device.last_image.is_some() {
        // A broken plugin shouldn't blank the display...
        Screen::new("The last screen that worked", None)
    } else if has_failed {
        Screen::notice(canvas, "Nothing to show yet", "Open Ferropaper to see what went wrong.").await?
    } else {
        Screen::notice(canvas, "You're caught up!", "Nothing is scheduled right now.").await?
    };

    Ok(Screen { passed_over, ..screen })
}
