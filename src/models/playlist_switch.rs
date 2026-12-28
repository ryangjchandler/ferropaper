use laravel::db::Json;
use laravel::model::{BelongsTo, model, update};
use laravel::time::civil::{Date, Time};
use laravel::time::{Timestamp, ToSpan};

use crate::models::{Device, SavedPlaylist};

/// A time each week when a device changes to a saved playlist, until its next switch.
#[model]
pub struct PlaylistSwitch {
    pub id: u64,
    pub device_id: u64,
    #[belongs_to]
    pub device: BelongsTo<Device>,
    pub saved_playlist_id: u64,
    #[belongs_to]
    pub saved_playlist: BelongsTo<SavedPlaylist>,
    pub time: Time,
    /// From 1 for Monday to 7 for Sunday.
    pub days: Json<Vec<i8>>,
    /// Until when it has been acted on, which starts as when it was made.
    pub checked_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl PlaylistSwitch {
    /// Change a device's playlist, if a switch has come up since it last checked in.
    pub async fn run_due(device: &mut Device, now: Timestamp, timezone: &str) -> laravel::Result<()> {
        let mut latest: Option<(Timestamp, u64)> = None;
        for mut switch in Self::of(device).await? {
            // After a long absence, only the last of several matters...
            if let Some(time) = switch.last_before(now, timezone)?
                && time > switch.checked_at
            {
                latest = latest.max(Some((time, switch.saved_playlist_id)));
                update!(switch { checked_at: now }).await?;
            }
        }

        let Some((_, id)) = latest.filter(|(_, id)| Some(*id) != device.saved_playlist_id) else {
            return Ok(());
        };
        let saved = SavedPlaylist::find_or_fail(id).await?;
        if device.saved_playlist_id.is_none() && !device.playlist().await?.is_empty() {
            // Nobody is there to ask what should happen to it...
            let name = format!("{} before {}", device.label().name, saved.name);
            SavedPlaylist::save(device, &name).await?;
        }

        saved.restore(device).await
    }

    pub async fn of(device: &Device) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::device_id.eq(device.id))
            .with(Self::saved_playlist)
            .order_by(Self::time.asc())
            .order_by(Self::id.asc())
            .get()
            .await
    }

    /// The last time it came up, no later than `time`.
    fn last_before(&self, time: Timestamp, timezone: &str) -> laravel::Result<Option<Timestamp>> {
        let today = time.in_tz(timezone)?.date();

        for days in 0..=7 {
            if let Some(start) = self.on(today.checked_sub(days.days())?, timezone)?
                && start <= time
            {
                return Ok(Some(start));
            }
        }

        Ok(None)
    }

    /// The first time it comes up after `time`.
    pub fn next_after(&self, time: Timestamp, timezone: &str) -> laravel::Result<Option<Timestamp>> {
        let today = time.in_tz(timezone)?.date();

        for days in 0..=7 {
            if let Some(start) = self.on(today.checked_add(days.days())?, timezone)?
                && start > time
            {
                return Ok(Some(start));
            }
        }

        Ok(None)
    }

    fn on(&self, date: Date, timezone: &str) -> laravel::Result<Option<Timestamp>> {
        if !self.days.contains(&date.weekday().to_monday_one_offset()) {
            return Ok(None);
        }

        Ok(Some(date.to_datetime(self.time).in_tz(timezone)?.timestamp()))
    }
}
