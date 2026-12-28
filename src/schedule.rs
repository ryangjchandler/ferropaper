use laravel::db;
use laravel::time::civil::{Date, Time};
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

/// The days and hours something happens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, db::Json)]
pub struct Schedule {
    /// From 1 for Monday to 7 for Sunday.
    pub days: Vec<i8>,
    pub hours: Vec<Hours>,
    pub dates: Option<Dates>,
}

/// A stretch of a day. One that crosses midnight belongs to the day it starts on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hours {
    pub from: Time,
    /// The same as `from` for a whole day.
    pub until: Time,
}

/// The first and last days something can start on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, db::Json)]
pub struct Dates {
    pub first: Date,
    pub last: Date,
    /// Whether the year doesn't matter. The dates can then run past New Year.
    pub every_year: bool,
}

impl Schedule {
    pub fn daily(hours: Hours) -> Self {
        Self {
            days: (1..=7).collect(),
            hours: vec![hours],
            dates: None,
        }
    }

    /// When the hours that `time` falls in end, or `None` if it's outside them.
    pub fn end_after(&self, time: Timestamp, timezone: &str) -> laravel::Result<Option<Timestamp>> {
        let today = time.in_tz(timezone)?.date();
        let mut latest = None;

        for date in [today.checked_sub(1.day())?, today] {
            if !self.includes(date) {
                continue;
            }
            for hours in &self.hours {
                let (start, end) = hours.on(date, timezone)?;
                if start <= time && time < end {
                    latest = latest.max(Some(end));
                }
            }
        }

        Ok(latest)
    }

    pub fn is_active(&self, time: Timestamp, timezone: &str) -> laravel::Result<bool> {
        Ok(self.end_after(time, timezone)?.is_some())
    }

    fn includes(&self, date: Date) -> bool {
        self.days.contains(&date.weekday().to_monday_one_offset()) && self.dates.is_none_or(|dates| dates.include(date))
    }
}

impl Hours {
    fn on(self, date: Date, timezone: &str) -> laravel::Result<(Timestamp, Timestamp)> {
        let end_date = if self.until <= self.from {
            date.checked_add(1.day())?
        } else {
            date
        };

        Ok((
            date.to_datetime(self.from).in_tz(timezone)?.timestamp(),
            end_date.to_datetime(self.until).in_tz(timezone)?.timestamp(),
        ))
    }
}

impl Dates {
    fn include(self, date: Date) -> bool {
        if !self.every_year {
            return self.first <= date && date <= self.last;
        }

        let day = |date: Date| (date.month(), date.day());
        let (first, last, date) = (day(self.first), day(self.last), day(date));

        if first <= last {
            first <= date && date <= last
        } else {
            first <= date || date <= last
        }
    }
}
