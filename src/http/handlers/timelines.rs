use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::config::display::Display;
use crate::models::{CheckIn, Device};
use crate::playlist::PassedOver;
use crate::special_function::SpecialFunction;

#[laravel::query]
pub struct ShowTimeline {
    date: Option<Date>,
}

#[derive(Serialize)]
struct CheckInSummary {
    id: u64,
    /// The local time.
    time: String,
    screen: String,
    trigger: Option<String>,
    special_function: SpecialFunction,
    passed_over: Vec<PassedOver>,
    refresh_rate: i32,
    battery_percent: Option<i32>,
    wifi_signal: Option<i32>,
}

/// Show what a device was sent on one day, and why.
pub async fn show(
    device: Device,
    Query(query): Query<ShowTimeline>,
    display: Section<Display>,
) -> laravel::Result<Page> {
    let timezone = display.timezone.as_str();
    let today = laravel::now().timestamp().in_tz(timezone)?.date();
    let date = query.date.unwrap_or(today);
    let next = date.checked_add(1.day())?;
    let midnight = |date: Date| -> laravel::Result<_> { Ok(date.in_tz(timezone)?.timestamp()) };

    let mut check_ins = Vec::new();
    for check_in in CheckIn::query()
        .filter(
            CheckIn::device_id.eq(device.id)
                & CheckIn::created_at.ge(midnight(date)?)
                & CheckIn::created_at.lt(midnight(next)?),
        )
        .order_by(CheckIn::id.desc())
        .get()
        .await?
    {
        check_ins.push(CheckInSummary {
            id: check_in.id,
            time: check_in.created_at.in_tz(timezone)?.strftime("%H:%M").to_string(),
            screen: check_in.screen,
            trigger: check_in.trigger,
            special_function: check_in.special_function,
            passed_over: check_in.passed_over.0,
            refresh_rate: check_in.refresh_rate,
            battery_percent: check_in.battery_percent,
            wifi_signal: check_in.wifi_signal,
        });
    }

    Ok(inertia::render(
        "Devices/Timeline",
        props! {
            device => device.label(),
            day => date.strftime("%A %-d %B").to_string(),
            older => date.checked_sub(1.day())?,
            newer => (date < today).then_some(next),
            check_ins,
        },
    ))
}
