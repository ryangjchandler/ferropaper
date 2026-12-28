use laravel::db;
use laravel::task;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::playlist::Problem;
use crate::plugins::{self, Drawing};
use crate::screen::{self, Canvas, Part};

/// How tall the bar is, in plugins' pixels, with the line below it.
pub const HEIGHT: u32 = 30;
const LINE: u32 = 2;
const MARGIN: u32 = 14;
const GAP: u32 = 16;
/// The widget that says when the screen was updated, so that nothing else has to.
const LAST_UPDATED: &str = "last-updated";

/// The plugins whose widgets are in a device's status bar, from left to right.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, db::Json)]
pub struct StatusBar {
    pub left: Vec<String>,
    pub right: Vec<String>,
}

impl Default for StatusBar {
    fn default() -> Self {
        Self {
            left: vec![LAST_UPDATED.to_owned()],
            right: vec!["wifi".to_owned(), "battery".to_owned()],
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

impl StatusBar {
    pub fn is_empty(&self) -> bool {
        self.left.is_empty() && self.right.is_empty()
    }

    pub fn plugins(&self) -> impl Iterator<Item = &String> {
        self.left.iter().chain(&self.right)
    }

    pub fn says_updated(&self) -> bool {
        self.plugins().any(|name| name == LAST_UPDATED)
    }

    /// Take a plugin's widget out.
    pub fn remove(&mut self, plugin: &str) {
        self.left.retain(|name| name != plugin);
        self.right.retain(|name| name != plugin);
    }

    /// The space each widget can use.
    pub fn widget_size(width: u32) -> (u32, u32) {
        (width.saturating_sub(2 * MARGIN), HEIGHT - LINE)
    }

    /// Draw the bar across the top of a screen. A widget that fails or doesn't fit is left out.
    pub async fn draw(&self, readings: &Readings, width: u32) -> laravel::Result<(Vec<Part>, Vec<Problem>)> {
        let size = Self::widget_size(width);
        let (mut start, mut end) = (MARGIN, width.saturating_sub(MARGIN));
        let mut problems = Vec::new();
        let mut parts = vec![Part {
            x: 0,
            y: HEIGHT - LINE,
            width,
            height: LINE,
            elements: format!(r#"<rect width="{width}" height="{LINE}"/>"#),
        }];

        // Both sides fill up towards the middle...
        let left = self.left.iter().map(|plugin| (plugin, true));
        let right = self.right.iter().rev().map(|plugin| (plugin, false));
        for (plugin, is_left) in left.chain(right) {
            let mut report = |message, is_skip| {
                problems.push(Problem {
                    plugin: plugin.clone(),
                    message,
                    is_skip,
                });
            };
            let (elements, width) = match plugins::render_widget(plugin, size, readings).await? {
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
        }

        Ok((parts, problems))
    }

    /// Draw the bar by itself, as it would be on a screen like this one.
    pub async fn preview(&self, readings: &Readings, canvas: Canvas) -> laravel::Result<(Vec<u8>, Vec<Problem>)> {
        let upright = canvas.upright();
        let canvas = Canvas {
            height: (HEIGHT as f32 * canvas.scale).round() as u32,
            bar_height: 0,
            ..upright
        };
        let (parts, problems) = self.draw(readings, canvas.size().0).await?;
        let image = task::spawn_blocking(move || screen::render(&canvas, &parts)).await??;

        Ok((image, problems))
    }
}
