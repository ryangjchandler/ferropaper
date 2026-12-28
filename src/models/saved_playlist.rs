use laravel::db::{self, Json};
use laravel::model::{create, model, update};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Device, Layout, Look, PlaylistItem, Slot, Webhook};
use crate::plugins;
use crate::schedule::Schedule;

/// A copy of a playlist to bring back later, on any device.
#[model]
pub struct SavedPlaylist {
    pub id: u64,
    pub name: String,
    pub items: Json<Vec<SavedItem>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Everything someone chose about a playlist item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedItem {
    pub name: Option<String>,
    pub layout: Layout,
    pub slots: Vec<Slot>,
    pub duration: Option<i32>,
    pub schedule: Option<Schedule>,
    #[serde(default)]
    pub look: Option<Look>,
    pub is_important: bool,
    pub is_hidden: bool,
    /// Whether guest mode shows it.
    pub is_for_guests: bool,
}

impl SavedItem {
    async fn all_of(device: &Device) -> laravel::Result<Vec<Self>> {
        let items = device.playlist().await?;

        Ok(items.into_iter().map(|item| Self::new(item, device)).collect())
    }

    fn new(item: PlaylistItem, device: &Device) -> Self {
        Self {
            is_for_guests: device.guest_item_id == Some(item.id),
            name: item.name,
            layout: item.layout,
            slots: item.slots.0,
            duration: item.duration,
            schedule: item.schedule,
            look: item.look,
            is_important: item.is_important,
            is_hidden: item.is_hidden,
        }
    }
}

impl SavedPlaylist {
    /// Save a device's playlist under a name, over any that has it. The device then counts as showing it.
    pub async fn save(device: &mut Device, name: &str) -> laravel::Result<()> {
        let items = SavedItem::all_of(device).await?;
        let saved = Self::update_or_create(Self::name.eq(name), create!(SavedPlaylist { items: items, .. })).await?;

        update!(device {
            saved_playlist_id: saved.id
        })
        .await
    }

    /// Replace a device's playlist with this one. Changes to the saved playlist it's showing are saved first.
    pub async fn restore(&self, device: &mut Device) -> laravel::Result<()> {
        let names = plugins::names().await?;

        db::transaction(async |_| {
            if let Some(id) = device.saved_playlist_id
                && let Some(mut current) = Self::query().filter(Self::id.eq(id)).first().await?
            {
                let items = SavedItem::all_of(device).await?;
                update!(current { items: items }).await?;
            }
            // It may just have changed, if it's the one that was showing...
            let items = Self::find_or_fail(self.id).await?.items.0;

            PlaylistItem::query()
                .filter(PlaylistItem::device_id.eq(device.id))
                .delete()
                .await?;

            let mut guest_item_id = None;
            let known = items
                .into_iter()
                .filter(|item| item.slots.iter().all(|slot| names.contains(&slot.plugin)));
            for (position, item) in (1..).zip(known) {
                let created = create!(PlaylistItem {
                    device_id: device.id,
                    position: position,
                    name: item.name,
                    layout: item.layout,
                    slots: item.slots,
                    duration: item.duration,
                    schedule: item.schedule,
                    look: item.look,
                    is_important: item.is_important,
                    is_hidden: item.is_hidden,
                    ..
                })
                .await?;
                if item.is_for_guests {
                    guest_item_id = Some(created.id);
                }
            }

            update!(device {
                saved_playlist_id: self.id,
                guest_item_id: guest_item_id,
            })
            .await
        })
        .await?;

        Webhook::prune().await
    }
}
