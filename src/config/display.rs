use laravel::config::Section;
use laravel::time::{Timestamp, ZonedDateTime};

use crate::quiet_hours::QuietHours;

pub const REFRESH_RATE_SECONDS: i64 = 300;

#[derive(Debug, Clone, Section)]
pub struct Display {
    /// The IANA time zone that screens show times in.
    #[env("DISPLAY_TIMEZONE", default = "UTC")]
    pub timezone: String,

    /// The plugin every device shows, named after its file in `plugins/`.
    #[env("DISPLAY_PLUGIN", default = "clock")]
    pub plugin: String,

    /// When devices sleep instead of refreshing, in the time zone above.
    #[env("DISPLAY_QUIET_HOURS")]
    pub quiet_hours: Option<QuietHours>,
}

impl Display {
    /// When a device that checks in at `time` should wake, if that's during quiet hours.
    pub fn quiet_until(&self, time: Timestamp) -> laravel::Result<Option<ZonedDateTime>> {
        match &self.quiet_hours {
            Some(quiet_hours) => quiet_hours.end_after(time, &self.timezone),
            None => Ok(None),
        }
    }

    /// How many seconds a device that checks in at `time` should sleep.
    pub fn refresh_rate(&self, time: Timestamp) -> laravel::Result<i64> {
        Ok(self.quiet_until(time)?.map_or(REFRESH_RATE_SECONDS, |end| {
            // A device's clock drifts, so it can wake just before the end. Don't send it back for a few seconds...
            (end.timestamp().as_second() - time.as_second()).max(60)
        }))
    }
}
