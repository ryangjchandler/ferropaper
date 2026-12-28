use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

use crate::models::PlaylistItem;

/// What other software last sent to one place in a playlist.
#[model]
pub struct Webhook {
    pub id: u64,
    /// The slot's key, which is the secret part of its address.
    pub key: String,
    /// An object, or an image as a data URL.
    pub data: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Webhook {
    pub async fn last_sent(key: &str) -> laravel::Result<Option<Value>> {
        let webhook = Self::query().filter(Self::key.eq(key)).first().await?;

        Ok(webhook.map(|webhook| webhook.data))
    }

    /// Delete what was sent to slots that are gone.
    pub async fn prune() -> laravel::Result<()> {
        let keys: Vec<String> = PlaylistItem::query()
            .get()
            .await?
            .into_iter()
            .flat_map(|item| item.slots.0)
            .filter_map(|slot| slot.key)
            .collect();
        Self::query().filter(Self::key.is_not_in(keys)).delete().await?;

        Ok(())
    }
}
