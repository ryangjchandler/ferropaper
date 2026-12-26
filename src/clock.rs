use laravel::time::Timestamp;

use crate::screen;

const FILENAME_PREFIX: &str = "screen-clock1-";

/// A screen showing the time and date of one minute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    minute: Timestamp,
}

impl Clock {
    pub fn now() -> Self {
        Self::at(laravel::now().timestamp().as_second()).expect("the current time is a valid timestamp")
    }

    pub fn at(timestamp: i64) -> Option<Self> {
        let start_of_minute = timestamp.checked_sub(timestamp.rem_euclid(60))?;
        let minute = Timestamp::from_second(start_of_minute).ok()?;

        Some(Self { minute })
    }

    pub fn from_filename(filename: &str) -> Option<Self> {
        Self::at(filename.strip_prefix(FILENAME_PREFIX)?.parse().ok()?)
    }

    /// The name a device saves this screen under. It must end in a ten-digit timestamp.
    pub fn filename(self) -> String {
        format!("{FILENAME_PREFIX}{}", self.timestamp())
    }

    pub fn timestamp(self) -> i64 {
        self.minute.as_second()
    }

    /// Draw the screen as a 1-bit PNG.
    pub fn render(self, timezone: &str) -> laravel::Result<Vec<u8>> {
        let local = self.minute.in_tz(timezone)?;

        screen::render(&format!(
            r#"<g font-family="Instrument Serif" text-anchor="middle">
                <text x="400" y="290" font-size="300">{}</text>
                <text x="400" y="400" font-size="64">{}</text>
            </g>"#,
            local.strftime("%H:%M"),
            local.strftime("%A %-d %B"),
        ))
    }
}
