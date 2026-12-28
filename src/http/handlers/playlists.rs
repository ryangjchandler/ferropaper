use std::collections::HashMap;

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::DateTime;
use laravel::url;
use serde::Serialize;

use crate::config::display::Display;
use crate::models::{Device, DeviceLabel, Layout, Look, PlaylistItem, PlaylistSwitch, SavedPlaylist};
use crate::playlist::{self, Absence, Problem};
use crate::plugins::{self, PermissionRequest, SettingSummary, WebhookKind};
use crate::schedule::{Dates, Schedule};

/// How far ahead to list the screens to come.
const HOURS_AHEAD: i64 = 6;
const MAX_AHEAD: usize = 12;

#[laravel::query]
pub struct ShowPlaylist {
    /// A local time to show the playlist at, instead of now.
    at: Option<DateTime>,
}

#[derive(Serialize)]
struct ItemSummary {
    id: u64,
    name: Option<String>,
    layout: Layout,
    slots: Vec<SlotSummary>,
    duration: Option<i32>,
    schedule: Option<Schedule>,
    look: Look,
    is_important: bool,
    is_hidden: bool,
    absence: Option<Absence>,
    is_stale: bool,
    problems: Vec<Problem>,
    is_last_shown: bool,
    seconds_since_shown: Option<i64>,
    /// Changes whenever the item does, so that browsers fetch its preview again.
    version: i64,
}

#[derive(Serialize)]
struct SlotSummary {
    plugin: String,
    webhook: Option<WebhookSummary>,
    settings: Vec<SettingSummary>,
    /// Whether it fetches data, and how many seconds it was told to keep that.
    fetches: bool,
    refresh: Option<i32>,
}

#[derive(Serialize)]
struct WebhookSummary {
    kind: WebhookKind,
    url: String,
}

#[derive(Serialize)]
struct SavedSummary {
    id: u64,
    name: String,
    count: usize,
    /// Whether the device is showing it.
    is_showing: bool,
}

#[derive(Serialize)]
struct SwitchSummary {
    id: u64,
    playlist: String,
    /// Such as `18:00`.
    time: String,
    days: Vec<i8>,
    dates: Option<Dates>,
}

#[derive(Serialize)]
struct NextSwitch {
    /// The local day and time.
    time: String,
    playlist: String,
}

#[derive(Serialize)]
struct Upcoming {
    /// The local time.
    time: String,
    item_id: Option<u64>,
}

pub async fn show(
    device: Device,
    Query(query): Query<ShowPlaylist>,
    display: Section<Display>,
) -> laravel::Result<Page> {
    let timezone = display.timezone.as_str();
    let now = laravel::now().timestamp();
    let time = match query.at {
        Some(at) => at.in_tz(timezone)?.timestamp(),
        None => now,
    };

    let items = device.playlist().await?;
    let absences = playlist::absences(&items, time, timezone)?;
    let last_shown = playlist::last_shown(&items);
    let mut requests: HashMap<String, PermissionRequest> = HashMap::new();
    let mut summaries = Vec::new();
    // Whether each item would be shown when its turn comes...
    let mut can_show = Vec::new();

    for (index, item) in items.iter().enumerate() {
        let mut slots = Vec::new();
        let mut blocked = 0;
        for slot in item.slots.iter() {
            if let Some(request) = plugins::permission_request(&slot.plugin).await? {
                requests.insert(slot.plugin.clone(), request);
                blocked += 1;
            }
            slots.push(SlotSummary {
                plugin: slot.plugin.clone(),
                webhook: plugins::webhook_kind(&slot.plugin)
                    .await?
                    .zip(slot.key.as_ref())
                    .map(|(kind, key)| WebhookSummary {
                        kind,
                        url: url::to(&format!("/api/webhooks/{key}")).to_string(),
                    }),
                settings: plugins::settings(&slot.plugin)
                    .await?
                    .unwrap_or_default()
                    .summarize(&slot.choices),
                fetches: plugins::fetches(&slot.plugin).await?,
                refresh: slot.refresh,
            });
        }
        let problems = item.problems(device.canvas_for(item)).await?;
        let is_stale = item.has_been_unchanged(device.stale_after_days, time);
        can_show.push(problems.len() + blocked < slots.len() && !is_stale);

        summaries.push(ItemSummary {
            id: item.id,
            name: item.name.clone(),
            layout: item.layout,
            slots,
            duration: item.duration,
            schedule: item.schedule.clone(),
            look: item.look.unwrap_or_default(),
            is_important: item.is_important,
            is_hidden: item.is_hidden,
            absence: absences[index],
            is_stale,
            problems,
            is_last_shown: last_shown == Some(index),
            seconds_since_shown: item.shown_at.map(|shown| now.as_second() - shown.as_second()),
            version: item.updated_at.as_millisecond(),
        });
    }

    let start = query
        .at
        .map_or_else(|| device.due_at.map_or(now, |due_at| due_at.max(now)), |_| time);
    let switches = PlaylistSwitch::of(&device).await?;
    let week_later = time.checked_add((7 * 24).hours())?;
    let next_switch = PlaylistSwitch::changes(&switches, time, timezone)?
        .into_iter()
        .filter(|change| time < change.time && change.time <= week_later)
        .min_by_key(|change| change.time);
    let switches: Vec<SwitchSummary> = switches
        .into_iter()
        .map(|switch| SwitchSummary {
            id: switch.id,
            playlist: switch.saved_playlist.name.clone(),
            time: switch.time.strftime("%H:%M").to_string(),
            days: switch.days.0,
            dates: switch.dates,
        })
        .collect();
    let saved: Vec<SavedSummary> = SavedPlaylist::query()
        .order_by(SavedPlaylist::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|playlist| SavedSummary {
            id: playlist.id,
            count: playlist.items.len(),
            is_showing: device.saved_playlist_id == Some(playlist.id),
            name: playlist.name,
        })
        .collect();
    // What comes after that is up to another playlist...
    let end = start.checked_add(HOURS_AHEAD.hours())?;
    let end = next_switch.as_ref().map_or(end, |change| end.min(change.time));
    let upcoming = upcoming(&device, &items, &can_show, (start, end), timezone)?;
    let next_switch = match next_switch {
        Some(change) => Some(NextSwitch {
            time: change.time.in_tz(timezone)?.strftime("%A at %H:%M").to_string(),
            playlist: SavedPlaylist::find_or_fail(change.saved_playlist_id).await?.name,
        }),
        None => None,
    };
    let gap = first_gap(&items, time, timezone)?;
    let others: Vec<DeviceLabel> = Device::query()
        .filter(Device::id.ne(device.id))
        .order_by(Device::id.asc())
        .get()
        .await?
        .iter()
        .map(Device::label)
        .collect();

    Ok(inertia::render(
        "Playlists/Show",
        props! {
            device => device.label(),
            refresh_rate => device.refresh_rate,
            repeats_screen => device.repeats_screen,
            stale_after_days => device.stale_after_days,
            other_devices => others,
            items => summaries,
            bit_depths => device.bit_depths(),
            permission_requests => requests,
            upcoming,
            next_switch,
            saved_playlists => saved,
            switches,
            gap,
            at => query.at.map(|at| at.strftime("%Y-%m-%dT%H:%M").to_string()),
            plugins => plugins::by_use().await?.0,
            timezone => display.timezone.clone(),
        },
    ))
}

/// Work through the check-ins to come, as long as nothing changes.
fn upcoming(
    device: &Device,
    items: &[PlaylistItem],
    can_show: &[bool],
    (start, end): (Timestamp, Timestamp),
    timezone: &str,
) -> laravel::Result<Vec<Upcoming>> {
    let quiet_hours = device.quiet_hours().map(Schedule::daily);
    let mut last_shown = playlist::last_shown(items);
    let mut is_new: Vec<bool> = items.iter().map(|item| item.shown_at.is_none()).collect();
    let mut time = start;
    let mut upcoming = Vec::new();

    while time < end && upcoming.len() < MAX_AHEAD {
        let absences = playlist::absences(items, time, timezone)?;
        let turns = match last_shown.filter(|_| device.repeats_screen) {
            Some(index) => playlist::turns_from(index, items.len()),
            None => playlist::turns(&is_new, last_shown),
        };
        let next = turns
            .into_iter()
            .find(|&index| absences[index].is_none() && can_show[index]);
        if let Some(index) = next {
            is_new[index] = false;
            last_shown = Some(index);
        }
        upcoming.push(Upcoming {
            time: time.in_tz(timezone)?.strftime("%H:%M").to_string(),
            item_id: next.map(|index| items[index].id),
        });

        let asleep_until = match &quiet_hours {
            Some(quiet_hours) => quiet_hours.end_after(time, timezone)?,
            None => None,
        };
        let refresh_rate = next
            .and_then(|index| items[index].duration)
            .unwrap_or(device.refresh_rate);
        time = match asleep_until {
            Some(end) => end,
            None => time.checked_add(i64::from(refresh_rate).seconds())?,
        };
    }

    Ok(upcoming)
}

/// When nothing is scheduled next, in the coming week.
fn first_gap(items: &[PlaylistItem], start: Timestamp, timezone: &str) -> laravel::Result<Option<String>> {
    let visible: Vec<&Schedule> = items
        .iter()
        .filter(|item| !item.is_hidden)
        .map_while(|item| item.schedule.as_ref())
        .collect();
    let visible_count = items.iter().filter(|item| !item.is_hidden).count();
    // An item without a schedule fills every gap...
    if visible.len() < visible_count || items.is_empty() {
        return Ok(None);
    }

    let end = start.checked_add((7 * 24).hours())?;
    let mut time = start;
    while time < end {
        let mut covered_until = None;
        for schedule in &visible {
            covered_until = covered_until.max(schedule.end_after(time, timezone)?);
        }
        match covered_until {
            Some(until) => time = until,
            None => return Ok(Some(time.in_tz(timezone)?.strftime("%A at %H:%M").to_string())),
        }
    }

    Ok(None)
}
