use laravel::time::{Timestamp, ToSpan, ZonedDateTime, civil::Time};

/// A daily stretch when a device sleeps. It can cross midnight.
#[derive(Debug, Clone, Copy)]
pub struct QuietHours {
    pub from: Time,
    pub until: Time,
}

impl QuietHours {
    /// When the quiet hours that `time` falls in end, or `None` if it's outside them.
    pub fn end_after(&self, time: Timestamp, timezone: &str) -> laravel::Result<Option<ZonedDateTime>> {
        let local = time.in_tz(timezone)?;
        let now = local.time();
        let is_quiet = if self.from < self.until {
            self.from <= now && now < self.until
        } else {
            self.from <= now || now < self.until
        };

        if !is_quiet {
            return Ok(None);
        }

        let date = if now < self.until {
            local.date()
        } else {
            local.date().checked_add(1.day())?
        };

        Ok(Some(date.to_datetime(self.until).in_tz(timezone)?))
    }
}
