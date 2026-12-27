use std::str::FromStr;

use laravel::time::{Timestamp, ToSpan, ZonedDateTime, civil::Time};

/// A daily stretch when devices sleep, written as `23:00-07:00`. It can cross midnight.
#[derive(Debug, Clone, Copy)]
pub struct QuietHours {
    start: Time,
    end: Time,
}

impl QuietHours {
    /// When the quiet hours that `time` falls in end, or `None` if it's outside them.
    pub fn end_after(&self, time: Timestamp, timezone: &str) -> laravel::Result<Option<ZonedDateTime>> {
        let local = time.in_tz(timezone)?;
        let now = local.time();
        let is_quiet = if self.start < self.end {
            self.start <= now && now < self.end
        } else {
            self.start <= now || now < self.end
        };

        if !is_quiet {
            return Ok(None);
        }

        let date = if now < self.end {
            local.date()
        } else {
            local.date().checked_add(1.day())?
        };

        Ok(Some(date.to_datetime(self.end).in_tz(timezone)?))
    }
}

impl FromStr for QuietHours {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let time = |time: &str| Time::strptime("%H:%M", time.trim()).ok();

        value
            .split_once('-')
            .and_then(|(start, end)| Some((time(start)?, time(end)?)))
            .filter(|(start, end)| start != end)
            .map(|(start, end)| Self { start, end })
            .ok_or("expected two different times, such as `23:00-07:00`")
    }
}
