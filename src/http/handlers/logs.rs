use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::config::display::Display;
use crate::models::{Device, LogEntry, LogSource};

const PAGE_SIZE: u64 = 100;

#[derive(Serialize)]
struct EntrySummary {
    id: u64,
    source: LogSource,
    message: String,
    details: Value,
    /// The local date and time.
    time: String,
}

#[laravel::query]
pub struct ShowLogs {
    source: Option<LogSource>,
}

pub async fn index(device: Device, Query(query): Query<ShowLogs>, display: Section<Display>) -> laravel::Result<Page> {
    let mut entries = LogEntry::query()
        .filter(LogEntry::device_id.eq(device.id))
        .order_by(LogEntry::id.desc())
        .limit(PAGE_SIZE);
    if let Some(source) = query.source {
        entries = entries.filter(LogEntry::source.eq(source));
    }

    let mut summaries = Vec::new();
    for entry in entries.get().await? {
        summaries.push(EntrySummary {
            id: entry.id,
            source: entry.source,
            message: entry.message,
            details: entry.details,
            time: entry
                .created_at
                .in_tz(&display.timezone)?
                .strftime("%-d %B, %H:%M:%S")
                .to_string(),
        });
    }

    Ok(inertia::render(
        "Devices/Logs",
        props! {
            device => device.label(),
            source => query.source,
            entries => summaries,
        },
    ))
}

#[laravel::input]
struct Upload {
    logs: Vec<Value>,
}

pub async fn store(request: Request) -> laravel::Result<StatusCode> {
    let device = Device::authenticate(&request).await?;
    let upload: Upload = request.json()?;

    for entry in upload.logs {
        tracing::warn!(device = device.friendly_id, %entry, "device log");

        let message = entry["message"]
            .as_str()
            .map_or_else(|| entry.to_string(), str::to_owned);
        LogEntry::record(device.id, LogSource::Device, message, entry).await?;
    }

    Ok(StatusCode::NO_CONTENT)
}
