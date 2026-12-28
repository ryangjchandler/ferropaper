use laravel::config::Section;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::config::display::Display;
use crate::http::handlers::screens;
use crate::models::{CheckIn, Device, LogEntry, LogSource};
use crate::playlist::{self, PassedOver};
use crate::schedule::Schedule;

/// How long to keep a device's check-ins.
const HISTORY_DAYS: i64 = 30;

pub async fn show(display: Section<Display>, request: Request) -> laravel::Result<Json<Value>> {
    let mut device = Device::authenticate(&request).await?;
    let now = laravel::now().timestamp();
    let canvas = device.canvas();

    let mut items = device.playlist().await?;
    let absences = playlist::absences(&items, now, &display.timezone)?;
    let mut shown = None;
    let mut passed_over = Vec::new();
    let mut has_failed = false;

    let is_new: Vec<bool> = items.iter().map(|item| item.shown_at.is_none()).collect();
    for index in playlist::turns(&is_new, playlist::last_shown(&items)) {
        if absences[index].is_some() {
            continue;
        }

        let (image, problems) = items[index].draw(canvas).await?;
        for problem in problems.iter().filter(|problem| !problem.is_skip) {
            tracing::error!(plugin = problem.plugin, message = problem.message, "a plugin failed");
            LogEntry::record(
                device.id,
                LogSource::Plugin,
                problem.message.clone(),
                json!({ "plugin": problem.plugin, "screen": items[index].title() }),
            )
            .await?;
        }

        let reason = match image {
            Some(image) if items[index].is_stale(&image, device.stale_after_days).await? => {
                "Its screen hasn't changed for a while".to_owned()
            }
            Some(image) => {
                shown = Some((index, image));
                break;
            }
            None => {
                has_failed |= problems.iter().any(|problem| !problem.is_skip);
                problems
                    .into_iter()
                    .next()
                    .map_or_else(String::new, |problem| problem.message)
            }
        };
        passed_over.push(PassedOver {
            screen: items[index].title(),
            reason,
        });
    }

    let (item, title, image) = match shown {
        Some((index, image)) => {
            let item = &mut items[index];
            update!(item { shown_at: now }).await?;

            (Some(&items[index]), items[index].title(), image)
        }
        // A broken plugin shouldn't blank the display, so send the last screen that worked...
        None if has_failed && device.last_image.is_some() => (
            None,
            "The last screen that worked".to_owned(),
            device.last_image.clone().unwrap_or_default(),
        ),
        None => {
            let (title, message) = if has_failed {
                ("Nothing to show yet", "Open Ferropaper to see what went wrong.")
            } else {
                ("You're caught up!", "Nothing is scheduled right now.")
            };

            (None, title.to_owned(), playlist::notice(canvas, title, message).await?)
        }
    };

    let asleep_until = match device.quiet_hours() {
        Some(quiet_hours) => Schedule::daily(quiet_hours).end_after(now, &display.timezone)?,
        None => None,
    };
    // A device's clock drifts, so it can wake just before quiet hours end. Don't send it back for a few seconds...
    let refresh_rate = match asleep_until {
        Some(end) => (end.as_second() - now.as_second()).max(60) as i32,
        None => item.and_then(|item| item.duration).unwrap_or(device.refresh_rate),
    };
    let due_at = now.checked_add(i64::from(refresh_rate).seconds())?;

    let item_id = item.map(|item| item.id);
    device.check_in(&request, image, asleep_until, due_at).await?;
    create!(CheckIn {
        device_id: device.id,
        playlist_item_id: item_id,
        screen: title,
        trigger: request.header("update-source").map(str::to_owned),
        passed_over: passed_over,
        refresh_rate: refresh_rate,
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

    let filename = device.last_screen.as_deref().unwrap_or_default();

    Ok(Json(json!({
        "status": 0,
        "image_url": route!(screens::show, filename)?,
        "filename": filename,
        "refresh_rate": refresh_rate,
        "reset_firmware": false,
        "update_firmware": false,
        "firmware_url": null,
        "special_function": "none",
    })))
}
