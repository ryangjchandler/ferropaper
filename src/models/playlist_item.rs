use laravel::db::{self, Json};
use laravel::model::{BelongsTo, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{Device, SavedPlaylist, TextScale, Webhook};
use crate::schedule::Schedule;

/// A screen in a device's playlist.
#[model]
pub struct PlaylistItem {
    pub id: u64,
    pub device_id: u64,
    #[belongs_to]
    pub device: BelongsTo<Device>,
    /// Where it comes in the playlist, counting from 1.
    pub position: i32,
    pub name: Option<String>,
    pub layout: Layout,
    /// What goes in each part of the layout, from left to right, then top to bottom.
    pub slots: Json<Vec<Slot>>,
    /// How many seconds it stays on the screen, or `None` for the device's refresh rate.
    pub duration: Option<i32>,
    /// When it can be shown, or `None` for any time.
    pub schedule: Option<Schedule>,
    /// Whether nothing else shows during its schedule.
    /// How it's drawn, or `None` for the same as everything else on the device.
    pub look: Option<Look>,
    #[default]
    pub is_important: bool,
    #[default]
    pub is_hidden: bool,
    /// The hash of its last image, to tell when that changes.
    pub image_hash: Option<String>,
    pub changed_at: Option<Timestamp>,
    pub shown_at: Option<Timestamp>,
    /// The page that was last shown, counting from 1.
    #[default]
    pub page: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// What one item does differently from the device's display settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, db::Json)]
pub struct Look {
    pub bit_depth: Option<i32>,
    pub text_scale: Option<TextScale>,
    pub is_dark: Option<bool>,
    pub shows_status_bar: Option<bool>,
}

/// A plugin in one place, with what was chosen for its settings there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub plugin: String,
    /// Tells this place apart from every other, and is the secret part of its webhook's address.
    #[serde(default)]
    pub key: Option<String>,
    /// How many seconds to keep its data, or `None` for as long as the plugin says.
    #[serde(default)]
    pub refresh: Option<i32>,
    /// The chosen text or number under each setting's name.
    #[serde(default)]
    pub choices: Value,
}

impl PlaylistItem {
    /// Take a plugin out of every playlist, with the screens it's part of, and out of every status bar.
    pub async fn delete_with(plugin: &str) -> laravel::Result<()> {
        for item in Self::query().get().await? {
            if item.slots.iter().any(|slot| slot.plugin == plugin) {
                item.delete().await?;
            }
        }
        for mut device in Device::query().get().await? {
            let mut bar = device.widgets();
            bar.remove(plugin);
            if bar != device.widgets() {
                update!(device { status_bar: bar }).await?;
            }
        }

        Webhook::prune().await
    }
}

impl Slot {
    /// A plugin with its default settings.
    pub fn new(plugin: String) -> Self {
        Self {
            plugin,
            key: Some(Self::new_key()),
            refresh: None,
            choices: Value::Null,
        }
    }

    /// Every slot in a playlist, and in the saved ones.
    pub async fn all() -> laravel::Result<Vec<Self>> {
        let items = PlaylistItem::query().get().await?;
        let saved = SavedPlaylist::query().get().await?;

        Ok(items
            .into_iter()
            .flat_map(|item| item.slots.0)
            .chain(
                saved
                    .into_iter()
                    .flat_map(|playlist| playlist.items.0)
                    .flat_map(|item| item.slots),
            )
            .collect())
    }

    pub fn new_key() -> String {
        laravel::str::random(32)
    }
}

/// How a screen is split between plugins, named by TRMNL from the parts on its left, right, top and bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Enum)]
pub enum Layout {
    #[serde(rename = "full")]
    Full,
    #[serde(rename = "1Lx1R")]
    LeftRight,
    #[serde(rename = "1Tx1B")]
    TopBottom,
    #[serde(rename = "1Lx2R")]
    LeftTwoRight,
    #[serde(rename = "2Lx1R")]
    TwoLeftRight,
    #[serde(rename = "2Tx1B")]
    TwoTopBottom,
    #[serde(rename = "1Tx2B")]
    TopTwoBottom,
    #[serde(rename = "2x2")]
    Quarters,
}
