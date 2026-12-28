use laravel::db;
use laravel::task;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Slot;
use crate::playlist::{Drawn, Problem};
use crate::plugins::{self, Drawing};
use crate::screen::{self, Canvas, Part};

/// How tall the bar is, in plugins' pixels, with the line below it.
pub const HEIGHT: u32 = 30;
const LINE: u32 = 2;
const MARGIN: u32 = 14;
const GAP: u32 = 16;
/// The widget that says when the screen was updated, so that nothing else has to.
const LAST_UPDATED: &str = "last-updated";

/// The widgets in a device's status bar, from left to right.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, db::Json)]
pub struct StatusBar {
    pub left: Vec<Slot>,
    pub right: Vec<Slot>,
}

impl Default for StatusBar {
    fn default() -> Self {
        Self {
            left: vec![Self::widget(LAST_UPDATED)],
            right: vec![Self::widget("wifi"), Self::widget("battery")],
        }
    }
}

/// What widgets are told about the device. Each is `None` if it's unknown.
#[derive(Debug, Clone, Serialize)]
pub struct Readings {
    /// As a percentage.
    pub battery: Option<i32>,
    pub charging: Option<bool>,
    /// In dBm, where closer to zero is stronger.
    pub wifi: Option<i32>,
    /// When the oldest data on the screen was fetched, or `None` for now.
    #[serde(skip)]
    pub updated: Option<Timestamp>,
}

impl Readings {
    /// What to show while someone writes a widget.
    pub const EXAMPLE: Self = Self {
        battery: Some(80),
        charging: Some(false),
        wifi: Some(-58),
        updated: None,
    };
}

/// What a bar drew.
pub struct DrawnBar {
    pub parts: Vec<Part>,
    /// Where each widget that shows is.
    pub widgets: Vec<PlacedWidget>,
    pub problems: Vec<(String, Problem)>,
}

/// The space a widget takes up, in plugins' pixels.
pub struct PlacedWidget {
    /// Its side, and its index there, such as `left.0`.
    pub place: String,
    pub x: u32,
    pub width: u32,
}

impl StatusBar {
    pub fn is_empty(&self) -> bool {
        self.left.is_empty() && self.right.is_empty()
    }

    /// A plugin's widget with its default settings. Widgets can't have webhooks, so it needs no key.
    pub fn widget(plugin: &str) -> Slot {
        Slot {
            key: None,
            ..Slot::new(plugin.to_owned())
        }
    }

    pub fn widgets(&self) -> impl Iterator<Item = &Slot> {
        self.left.iter().chain(&self.right)
    }

    pub fn says_updated(&self) -> bool {
        self.widgets().any(|widget| widget.plugin == LAST_UPDATED)
    }

    /// Take a plugin's widget out.
    pub fn remove(&mut self, plugin: &str) {
        self.left.retain(|widget| widget.plugin != plugin);
        self.right.retain(|widget| widget.plugin != plugin);
    }

    /// The space each widget can use.
    pub fn widget_size(width: u32) -> (u32, u32) {
        (width.saturating_sub(2 * MARGIN), HEIGHT - LINE)
    }

    /// Draw the bar across the top of a screen. A widget that fails or doesn't fit is left out.
    pub async fn draw(&self, readings: &Readings, width: u32) -> laravel::Result<DrawnBar> {
        let size = Self::widget_size(width);
        let (mut start, mut end) = (MARGIN, width.saturating_sub(MARGIN));
        let mut problems = Vec::new();
        let mut placed = Vec::new();
        let mut parts = vec![Part {
            x: 0,
            y: HEIGHT - LINE,
            width,
            height: LINE,
            elements: format!(r#"<rect width="{width}" height="{LINE}"/>"#),
        }];

        // Both sides fill up towards the middle...
        let left = self
            .left
            .iter()
            .enumerate()
            .map(|(index, widget)| (format!("left.{index}"), widget, true));
        let right = self
            .right
            .iter()
            .enumerate()
            .rev()
            .map(|(index, widget)| (format!("right.{index}"), widget, false));
        for (place, widget, is_left) in left.chain(right) {
            let mut report = |message, is_skip| {
                let problem = Problem {
                    plugin: widget.plugin.clone(),
                    message,
                    is_skip,
                };
                problems.push((place.clone(), problem));
            };
            let (elements, width) = match plugins::render_widget(widget, size, readings).await? {
                Ok((Drawing::Elements(elements), width)) => (elements, width),
                Ok((Drawing::Skipped(reason), _)) => {
                    report(reason, true);
                    continue;
                }
                Err(message) => {
                    report(message, false);
                    continue;
                }
            };
            if width == 0 {
                continue;
            }
            if start + width > end {
                report("There's no room for it in the status bar".to_owned(), true);
                continue;
            }

            let x = if is_left { start } else { end - width };
            if is_left {
                start += width + GAP;
            } else {
                end = x.saturating_sub(GAP);
            }
            parts.push(Part {
                x,
                y: 0,
                width,
                height: size.1,
                elements,
            });
            placed.push(PlacedWidget { place, x, width });
        }

        Ok(DrawnBar {
            parts,
            widgets: placed,
            problems,
        })
    }

    /// The space for just the bar, on a screen like this one.
    pub fn strip(canvas: Canvas) -> Canvas {
        Canvas {
            height: (HEIGHT as f32 * canvas.scale).round() as u32,
            bar_height: 0,
            ..canvas.upright()
        }
    }

    /// Draw the bar by itself, with nothing below it.
    pub async fn preview(&self, readings: &Readings, canvas: Canvas) -> laravel::Result<Drawn> {
        let DrawnBar {
            parts,
            widgets,
            problems,
        } = self.draw(readings, canvas.size().0).await?;
        let image = task::spawn_blocking(move || screen::render(&canvas, &parts)).await??;

        Ok(Drawn {
            image: Some(image),
            fingerprint: String::new(),
            problems,
            widgets,
            has_page: true,
            refreshes_at: None,
        })
    }
}
