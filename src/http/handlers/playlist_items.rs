use std::collections::HashMap;

use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use serde_json::Value;

use crate::models::{Device, Layout, PlaylistItem, Slot, Webhook};
use crate::plugins;

#[laravel::input]
#[validate(anyone)]
pub struct StorePlaylistItem {
    #[validate(required)]
    layout: Layout,
    #[validate(required, max_items(4))]
    plugins: Vec<String>,
}

pub async fn store(device: Device, Valid(form): Valid<StorePlaylistItem>) -> laravel::Result<Redirect> {
    if form.plugins.len() != form.layout.slot_count() {
        invalid!(plugins => "Choose a plugin for each part of the screen.");
    }
    let (screens, _) = plugins::by_use().await?;
    if form.plugins.iter().any(|plugin| !screens.contains(plugin)) {
        invalid!(plugins => "Choose plugins from the list.");
    }

    let slots = form.plugins.into_iter().map(Slot::new).collect();
    device.add_to_playlist(form.layout, slots).await?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdatePlaylistItem {
    #[validate(max_length(60))]
    name: Option<String>,
    /// The settings of each slot, in order.
    #[serde(default)]
    slots: Vec<SlotSettings>,
}

#[laravel::input]
pub struct SlotSettings {
    /// How many seconds to keep its data, from 5 minutes to a day.
    #[validate(between(300, 86_400))]
    refresh: Option<i32>,
    #[serde(default)]
    settings: HashMap<String, Value>,
}

pub async fn update(
    _device: Device,
    mut item: PlaylistItem,
    Valid(form): Valid<UpdatePlaylistItem>,
) -> laravel::Result<Redirect> {
    let mut slots = item.slots.0.clone();
    let mut errors = InvalidInput::new();
    let mut is_valid = true;

    for (index, (slot, input)) in slots.iter_mut().zip(&form.slots).enumerate() {
        slot.key.get_or_insert_with(Slot::new_key);
        slot.refresh = input.refresh;
        // A plugin that can't be read keeps what was chosen before...
        let Some(settings) = plugins::settings(&slot.plugin).await? else {
            continue;
        };
        match settings.parse(&input.settings) {
            Ok(choices) => slot.choices = choices,
            Err(problems) => {
                is_valid = false;
                for (name, message) in problems {
                    errors.add(format!("slots.{index}.settings.{name}"), message);
                }
            }
        }
    }
    if !is_valid {
        return Err(errors.into());
    }

    let name = form.name.filter(|name| !name.is_empty());
    update!(item {
        name: name,
        slots: slots
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn destroy(_device: Device, item: PlaylistItem) -> laravel::Result<Redirect> {
    item.delete().await?;
    Webhook::prune().await?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(anyone)]
pub struct MovePlaylistItem {
    /// Where it goes, counting from 1.
    #[validate(required, min_value(1))]
    position: i32,
}

/// Move an item, and number the whole playlist again.
pub async fn reposition(
    device: Device,
    item: PlaylistItem,
    Valid(form): Valid<MovePlaylistItem>,
) -> laravel::Result<Redirect> {
    let mut items = device.playlist().await?;
    items.retain(|other| other.id != item.id);
    let index = (form.position as usize - 1).min(items.len());
    items.insert(index, item);

    db::transaction(async |_| {
        for (position, mut item) in (1..).zip(items) {
            update!(item { position: position }).await?;
        }
        Ok(())
    })
    .await?;

    Ok(Redirect::back())
}
