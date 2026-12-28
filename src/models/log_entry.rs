use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How long to keep what went wrong.
const DAYS_KEPT: i64 = 14;

/// Something that went wrong on a device, or in a plugin it was going to show.
#[model]
pub struct LogEntry {
    pub id: u64,
    pub device_id: u64,
    pub source: LogSource,
    pub message: String,
    pub details: Value,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LogSource {
    Device,
    Plugin,
}

impl LogEntry {
    pub async fn record(device_id: u64, source: LogSource, message: String, details: Value) -> laravel::Result<()> {
        let now = laravel::now().timestamp();

        create!(LogEntry {
            device_id: device_id,
            source: source,
            message: message,
            details: details,
            created_at: now,
        })
        .await?;
        Self::query()
            .filter(Self::device_id.eq(device_id) & Self::created_at.lt(now.checked_sub((DAYS_KEPT * 24).hours())?))
            .delete()
            .await?;

        Ok(())
    }
}
