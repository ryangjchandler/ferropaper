use std::hash::{DefaultHasher, Hash, Hasher};

use laravel::cache;
use laravel::model::update;
use laravel::prelude::*;
use laravel::task;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::models::{Device, Layout, PlaylistItem, Slot};
use crate::plugins::{self, Access, Drawing, Permissions};
use crate::screen::{self, Canvas, Part};
use crate::status_bar::{PlacedWidget, Readings, StatusBar};

/// Why an item can't be shown at some time, whatever it would draw.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Absence {
    Hidden,
    OutOfSchedule,
    /// An important item is in its schedule, and this isn't one.
    ImportantActive,
}

/// Something in a playlist item that couldn't be drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Problem {
    pub plugin: String,
    pub message: String,
    /// Whether the plugin chose to show nothing, rather than failing.
    pub is_skip: bool,
}

/// An item that was passed over when its turn came.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassedOver {
    pub screen: String,
    pub reason: String,
}

/// Why each item can't be shown at `time`, or `None` for those that can.
pub fn absences(items: &[PlaylistItem], time: Timestamp, timezone: &str) -> laravel::Result<Vec<Option<Absence>>> {
    let mut absences = Vec::new();
    for item in items {
        absences.push(if item.is_hidden {
            Some(Absence::Hidden)
        } else if let Some(schedule) = &item.schedule
            && !schedule.is_active(time, timezone)?
        {
            Some(Absence::OutOfSchedule)
        } else {
            None
        });
    }

    let is_important = |item: &PlaylistItem| item.is_important && item.schedule.is_some();
    if items
        .iter()
        .zip(&absences)
        .any(|(item, absence)| absence.is_none() && is_important(item))
    {
        for (item, absence) in items.iter().zip(&mut absences) {
            if !is_important(item) {
                absence.get_or_insert(Absence::ImportantActive);
            }
        }
    }

    Ok(absences)
}

/// What an item drew.
pub struct Drawn {
    /// There's no image if none of its slots has anything to show.
    pub image: Option<Vec<u8>>,
    /// A hash of what its slots drew. The status bar isn't part of it, since that changes by itself.
    pub fingerprint: String,
    /// What went wrong and where, such as in `slots.0` or `left.0`, which is in the status bar.
    pub problems: Vec<(String, Problem)>,
    /// Where the status bar's widgets are.
    pub widgets: Vec<PlacedWidget>,
    /// Whether any slot goes up to the page that was asked for. The others show their last.
    pub has_page: bool,
    /// When it first has new data, if every slot that has something to show fetches some.
    pub refreshes_at: Option<Timestamp>,
}

/// Where to look for the next screen: items that have never been shown, then those below the last one shown, starting
/// again from the top.
pub fn turns(is_new: &[bool], last_shown: Option<usize>) -> Vec<usize> {
    let next = last_shown.map_or(0, |index| index + 1);
    let mut turns: Vec<usize> = (0..is_new.len()).map(|turn| (next + turn) % is_new.len()).collect();
    turns.sort_by_key(|&index| !is_new[index]);

    turns
}

/// Where to look for a screen when it should be one item, or the closest below it that can be shown.
pub fn turns_from(index: usize, count: usize) -> Vec<usize> {
    (index..count).chain(0..index).collect()
}

pub fn last_shown(items: &[PlaylistItem]) -> Option<usize> {
    (0..items.len())
        .filter(|&index| items[index].shown_at.is_some())
        .max_by_key(|&index| items[index].shown_at)
}

/// The last item shown before the one that's showing now.
pub fn previously_shown(items: &[PlaylistItem]) -> Option<usize> {
    let last_shown = last_shown(items)?;

    (0..items.len())
        .filter(|&index| index != last_shown && items[index].shown_at.is_some())
        .max_by_key(|&index| items[index].shown_at)
}

/// Draw a message on a whole screen, for when there's nothing else to show.
pub async fn notice(canvas: Canvas, title: &str, message: &str) -> laravel::Result<Vec<u8>> {
    let words = Map::from_iter([
        ("title".to_owned(), Value::from(title)),
        ("message".to_owned(), Value::from(message)),
    ]);
    let source = include_str!("../plugins/system/notice.tsx");
    let (width, height) = canvas.size();

    let drawing = plugins::draw(
        "notice.tsx".to_owned(),
        source.to_owned(),
        Access::new(Permissions::default(), &Map::new()),
        words,
        (width, height),
    )
    .await?
    .map_err(laravel::Error::msg)?;
    let (Drawing::Elements(elements), _) = drawing else {
        return Err(laravel::Error::msg("the notice screen drew nothing"));
    };
    let part = Part {
        x: 0,
        y: 0,
        width,
        height,
        elements,
    };

    Ok(task::spawn_blocking(move || screen::render(&canvas, &[part])).await??)
}

impl Layout {
    /// The left, top, width and height of each part, counted in halves of the screen.
    fn parts(self) -> &'static [(u32, u32, u32, u32)] {
        match self {
            Self::Full => &[(0, 0, 2, 2)],
            Self::LeftRight => &[(0, 0, 1, 2), (1, 0, 1, 2)],
            Self::TopBottom => &[(0, 0, 2, 1), (0, 1, 2, 1)],
            Self::LeftTwoRight => &[(0, 0, 1, 2), (1, 0, 1, 1), (1, 1, 1, 1)],
            Self::TwoLeftRight => &[(0, 0, 1, 1), (0, 1, 1, 1), (1, 0, 1, 2)],
            Self::TwoTopBottom => &[(0, 0, 1, 1), (1, 0, 1, 1), (0, 1, 2, 1)],
            Self::TopTwoBottom => &[(0, 0, 2, 1), (0, 1, 1, 1), (1, 1, 1, 1)],
            Self::Quarters => &[(0, 0, 1, 1), (1, 0, 1, 1), (0, 1, 1, 1), (1, 1, 1, 1)],
        }
    }

    pub fn slot_count(self) -> usize {
        self.parts().len()
    }

    /// Place each part on a screen of this size.
    pub fn place(self, (width, height): (u32, u32)) -> Vec<Part> {
        self.parts()
            .iter()
            .map(|(x, y, across, down)| Part {
                x: x * width / 2,
                y: y * height / 2,
                width: across * width / 2,
                height: down * height / 2,
                elements: String::new(),
            })
            .collect()
    }

    /// Lines between the parts of a split screen.
    fn dividers(self, (width, height): (u32, u32)) -> Vec<Part> {
        let line = |x, y, width, height| Part {
            x,
            y,
            width,
            height,
            elements: format!(r#"<rect width="{width}" height="{height}"/>"#),
        };

        self.place((width, height))
            .into_iter()
            .flat_map(|part| {
                [
                    (part.x > 0).then(|| line(part.x - 1, part.y, 2, part.height)),
                    (part.y > 0).then(|| line(part.x, part.y - 1, part.width, 2)),
                ]
            })
            .flatten()
            .collect()
    }
}

impl PlaylistItem {
    pub fn title(&self) -> String {
        self.name.clone().unwrap_or_else(|| {
            let plugins: Vec<String> = self.slots.iter().map(|slot| plugins::describe(&slot.plugin)).collect();

            plugins.join(", ")
        })
    }

    /// Draw one of its pages, counting from 1, with the device's status bar if the canvas has room for one.
    pub async fn draw(&self, device: &Device, canvas: Canvas, page: u32) -> laravel::Result<Drawn> {
        Self::draw_slots(self.layout, &self.slots, Some(device), canvas, page).await
    }

    pub async fn draw_slots(
        layout: Layout,
        slots: &[Slot],
        device: Option<&Device>,
        canvas: Canvas,
        page: u32,
    ) -> laravel::Result<Drawn> {
        let mut parts = Vec::new();
        let mut problems = Vec::new();
        let mut refreshes = Vec::new();
        let mut fetches = Vec::new();
        let bar = device.filter(|_| canvas.bar_height > 0).map(Device::widgets);
        let bar_says_updated = bar.as_ref().is_some_and(StatusBar::says_updated);
        let mut has_page = page == 1;

        for (index, (slot, mut part)) in slots.iter().zip(layout.place(canvas.size())).enumerate() {
            let run = plugins::render(slot, (part.width, part.height), page, bar_says_updated).await?;
            match elements_of(slot, run.drawing) {
                Ok(elements) => {
                    has_page |= run.has_page;
                    part.elements = elements;
                    parts.push(part);
                    refreshes.push(run.refreshes_at);
                    fetches.push(run.fetched_at);
                }
                Err(problem) => problems.push((format!("slots.{index}"), problem)),
            }
        }
        if parts.is_empty() {
            return Ok(Drawn {
                image: None,
                fingerprint: String::new(),
                problems,
                widgets: Vec::new(),
                has_page,
                refreshes_at: None,
            });
        }

        let drawn: Vec<&str> = parts.iter().map(|part| part.elements.as_str()).collect();
        let fingerprint = plugins::sha256(drawn.join("\n").as_bytes());

        parts.extend(layout.dividers(canvas.size()));
        let mut widgets = Vec::new();
        if let Some((bar, device)) = bar.zip(device) {
            for part in &mut parts {
                part.y += canvas.bar_height;
            }
            // Pages turn without fetching anything, and one part can be older than another...
            let readings = Readings {
                updated: fetches.into_iter().flatten().min(),
                ..device.readings()
            };
            let bar = bar.draw(&readings, canvas.size().0).await?;
            parts.extend(bar.parts);
            problems.extend(bar.problems);
            widgets = bar.widgets;
            // The battery and the rest can change at any time too...
            refreshes.push(None);
        }
        let image = task::spawn_blocking(move || screen::render(&canvas, &parts)).await??;

        Ok(Drawn {
            image: Some(image),
            fingerprint,
            problems,
            widgets,
            has_page,
            // A slot that doesn't fetch can change at any time...
            refreshes_at: refreshes
                .into_iter()
                .collect::<Option<Vec<_>>>()
                .and_then(|times| times.into_iter().min()),
        })
    }

    /// Fetch its data again now. This also brings back a screen that was skipped for staying the same.
    pub async fn fetch_again(&mut self, device: &Device, canvas: Canvas) -> laravel::Result<()> {
        for (slot, part) in self.slots.iter().zip(self.layout.place(canvas.size())) {
            let size = (part.width, part.height);

            plugins::forget(slot, size).await?;
            cache::forget(&problem_key(slot, size)?).await?;
        }
        self.draw(device, canvas, 1).await?;

        update!(self {
            changed_at: laravel::now()
        })
        .await
    }

    /// Record the hash of what it drew, and whether it has been the same for more than this many days.
    pub async fn is_stale(&mut self, hash: &str, days: Option<i32>) -> laravel::Result<bool> {
        let now = laravel::now().timestamp();

        if self.image_hash.as_deref() != Some(hash) {
            update!(self {
                image_hash: hash.to_owned(),
                changed_at: now
            })
            .await?;
        }

        Ok(self.has_been_unchanged(days, now))
    }

    pub fn has_been_unchanged(&self, days: Option<i32>, time: Timestamp) -> bool {
        match (days, self.changed_at) {
            (Some(days), Some(changed_at)) => {
                time.as_second() - changed_at.as_second() >= i64::from(days) * 24 * 60 * 60
            }
            _ => false,
        }
    }

    /// What's wrong with each slot, from the last half a minute.
    pub async fn problems(&self, canvas: Canvas) -> laravel::Result<Vec<Problem>> {
        let mut problems = Vec::new();

        for (slot, part) in self.slots.iter().zip(self.layout.place(canvas.size())) {
            // A plugin that's waiting to be allowed hasn't gone wrong...
            if plugins::permission_request(&slot.plugin).await?.is_some() {
                continue;
            }

            let size = (part.width, part.height);
            let key = problem_key(slot, size)?;

            let problem: Option<Problem> = match cache::get(&key).await? {
                Some(problem) => problem,
                None => {
                    let problem = elements_of(slot, plugins::render(slot, size, 1, false).await?.drawing).err();
                    cache::put(&key, &problem, 30.seconds()).await?;
                    problem
                }
            };
            problems.extend(problem);
        }

        Ok(problems)
    }
}

/// Where the last problem of a slot is kept.
fn problem_key(slot: &Slot, size: (u32, u32)) -> laravel::Result<String> {
    let mut hasher = DefaultHasher::new();
    (serde_json::to_string(slot)?, size).hash(&mut hasher);

    Ok(format!("problem:{:016x}", hasher.finish()))
}

fn elements_of(slot: &Slot, drawing: Result<Drawing, String>) -> Result<String, Problem> {
    let problem = |message, is_skip| Problem {
        plugin: slot.plugin.clone(),
        message,
        is_skip,
    };

    match drawing {
        Ok(Drawing::Elements(elements)) => Ok(elements),
        Ok(Drawing::Skipped(reason)) => Err(problem(reason, true)),
        Err(message) => Err(problem(message, false)),
    }
}
