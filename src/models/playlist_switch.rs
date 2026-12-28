use laravel::db::Json;
use laravel::model::{BelongsTo, model, update};
use laravel::time::civil::{Date, Time};
use laravel::time::{Timestamp, ToSpan};

use crate::models::{Device, SavedPlaylist};
use crate::schedule::Dates;

/// A time when a device changes to a saved playlist, until its next switch.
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
    /// The day it starts and the day it ends, instead of days of the week. Weekly switches wait in between.
    pub dates: Option<Dates>,
    /// What to show after it ends, if there are no weekly switches.
    pub returns_to_id: Option<u64>,
    /// Until when it has been acted on, which starts as when it was made.
    pub checked_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// When a device changes to another playlist.
pub struct Change {
    pub time: Timestamp,
    pub saved_playlist_id: u64,
    /// The switch that causes it, among those it came from.
    switch: usize,
    kind: ChangeKind,
}

#[derive(Clone, Copy, PartialEq)]
enum ChangeKind {
    Week,
    Start,
    End,
}

/// When a switch between two dates is in charge.
struct Period {
    switch: usize,
    start: Timestamp,
    end: Timestamp,
}

impl Period {
    fn includes(&self, time: Timestamp) -> bool {
        self.start <= time && time < self.end
    }
}

impl PlaylistSwitch {
    /// Change a device's playlist, if a switch has come up since it last checked in.
    pub async fn run_due(device: &mut Device, now: Timestamp, timezone: &str) -> laravel::Result<()> {
        let mut switches = Self::of(device).await?;
        let mut due = Self::changes(&switches, now, timezone)?;
        due.retain(|change| change.time <= now && change.time > switches[change.switch].checked_at);
        for change in &due {
            update!(switches[change.switch] { checked_at: now }).await?;
        }

        // After a long absence, only the last of several matters...
        let Some(change) = due.into_iter().max_by_key(|change| change.time) else {
            return Ok(());
        };
        let switch = &mut switches[change.switch];
        if change.kind == ChangeKind::End {
            update!(switch { returns_to_id: None }).await?;
        }
        if device.saved_playlist_id == Some(change.saved_playlist_id) {
            return Ok(());
        }
        let saved = SavedPlaylist::find_or_fail(change.saved_playlist_id).await?;
        if device.saved_playlist_id.is_none() && !device.playlist().await?.is_empty() {
            // Nobody is there to ask what should happen to it...
            let name = format!("{} before {}", device.label().name, saved.name);
            SavedPlaylist::save(device, &name).await?;
        }
        if change.kind == ChangeKind::Start {
            update!(switch {
                returns_to_id: device.saved_playlist_id
            })
            .await?;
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

    /// When a device's switches change its playlist, for at least a week either side of `time`.
    pub fn changes(switches: &[Self], time: Timestamp, timezone: &str) -> laravel::Result<Vec<Change>> {
        let today = time.in_tz(timezone)?.date();
        let mut periods = Vec::new();
        for (index, switch) in switches.iter().enumerate() {
            periods.extend(switch.periods(index, today, timezone)?);
        }
        // One that was made too late to start waits for the next.
        periods.retain(|period| period.start >= switches[period.switch].created_at);

        let mut changes = Vec::new();
        for (index, switch) in switches.iter().enumerate() {
            for days in -7..=7 {
                if let Some(time) = switch.on(today.checked_add(days.days())?, timezone)?
                    && !periods.iter().any(|period| period.includes(time))
                {
                    changes.push(Change {
                        time,
                        saved_playlist_id: switch.saved_playlist_id,
                        switch: index,
                        kind: ChangeKind::Week,
                    });
                }
            }
        }
        for period in &periods {
            let switch = &switches[period.switch];
            changes.push(Change {
                time: period.start,
                saved_playlist_id: switch.saved_playlist_id,
                switch: period.switch,
                kind: ChangeKind::Start,
            });

            if let Some(id) = Self::after(period, &periods, switches, timezone)? {
                changes.push(Change {
                    time: period.end,
                    saved_playlist_id: id,
                    switch: period.switch,
                    kind: ChangeKind::End,
                });
            }
        }

        Ok(changes)
    }

    /// The playlist to show once a period ends.
    fn after(ended: &Period, periods: &[Period], switches: &[Self], timezone: &str) -> laravel::Result<Option<u64>> {
        let around = periods
            .iter()
            .filter(|period| period.includes(ended.end))
            .max_by_key(|period| period.start);
        if let Some(period) = around {
            return Ok(Some(switches[period.switch].saved_playlist_id));
        }

        let mut latest: Option<(Timestamp, u64)> = None;
        for switch in switches {
            if let Some(time) = switch.last_before(ended.end, timezone)? {
                latest = latest.max(Some((time, switch.saved_playlist_id)));
            }
        }

        Ok(latest.map(|(_, id)| id).or(switches[ended.switch].returns_to_id))
    }

    /// The last time a weekly switch came up, no later than `time`.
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

    /// When a weekly switch comes up on a date, if it does.
    fn on(&self, date: Date, timezone: &str) -> laravel::Result<Option<Timestamp>> {
        if self.dates.is_some() || !self.days.contains(&date.weekday().to_monday_one_offset()) {
            return Ok(None);
        }

        self.at(date, timezone).map(Some)
    }

    /// The times between two dates that are close enough to `today` to matter.
    fn periods(&self, index: usize, today: Date, timezone: &str) -> laravel::Result<Vec<Period>> {
        let Some(Dates {
            first,
            last,
            every_year,
        }) = self.dates
        else {
            return Ok(Vec::new());
        };
        let years = if every_year {
            // One that runs past New Year ends the year after it starts...
            let length = i16::from((last.month(), last.day()) <= (first.month(), first.day()));

            (today.year() - 2..=today.year() + 1)
                .map(|year| (year - first.year(), year + length - last.year()))
                .collect()
        } else {
            vec![(0, 0)]
        };

        years
            .into_iter()
            .map(|(to_start, to_end)| {
                Ok(Period {
                    switch: index,
                    start: self.at(first.checked_add(to_start.years())?, timezone)?,
                    end: self.at(last.checked_add(to_end.years())?, timezone)?,
                })
            })
            .collect()
    }

    fn at(&self, date: Date, timezone: &str) -> laravel::Result<Timestamp> {
        Ok(date.to_datetime(self.time).in_tz(timezone)?.timestamp())
    }
}
