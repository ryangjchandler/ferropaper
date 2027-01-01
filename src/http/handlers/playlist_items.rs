use std::collections::HashMap;

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::{InvalidInput, invalid};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::http::handlers::status_bars::{BarSummary, StatusBarInput};
use crate::models::{Device, Layout, Look, PlaylistItem, Slot, TextScale, Webhook};
use crate::plugins;
use crate::status_bar::StatusBar;

/// A screen as the builder edits it.
#[derive(Serialize)]
struct Draft {
    id: u64,
    name: Option<String>,
    layout: Layout,
    slots: Vec<SlotDraft>,
    look: Look,
}

#[derive(Serialize)]
struct SlotDraft {
    plugin: String,
    key: Option<String>,
    webhook_url: Option<String>,
    refresh: Option<i32>,
    /// Missing when the plugin can't be read.
    settings: Option<Map<String, Value>>,
}

pub async fn create(device: Device) -> laravel::Result<Page> {
    builder(&device, None).await
}

pub async fn edit(device: Device, item: PlaylistItem) -> laravel::Result<Page> {
    builder(&device, Some(item)).await
}

async fn builder(device: &Device, item: Option<PlaylistItem>) -> laravel::Result<Page> {
    let draft = match item {
        Some(item) => {
            let mut slots = Vec::new();
            for slot in item.slots.0 {
                let is_webhook = plugins::webhook_kind(&slot.plugin).await?.is_some();

                slots.push(SlotDraft {
                    webhook_url: slot
                        .key
                        .as_ref()
                        .filter(|_| is_webhook)
                        .map(|key| url::to(&format!("/api/webhooks/{key}")).to_string()),
                    settings: plugins::settings(&slot.plugin)
                        .await?
                        .map(|settings| settings.values(&slot.choices)),
                    plugin: slot.plugin,
                    key: slot.key,
                    refresh: slot.refresh,
                });
            }

            Some(Draft {
                id: item.id,
                name: item.name,
                layout: item.layout,
                slots,
                look: item.look.unwrap_or_default(),
            })
        }
        None => None,
    };
    let canvas = device.canvas().upright();

    Ok(inertia::render(
        "PlaylistItems/Edit",
        props! {
            device => device.label(),
            screen => json!({ "width": canvas.width, "height": canvas.height }),
            item => draft,
            catalogue => plugins::catalogue().await?,
            bit_depths => device.bit_depths(),
            shows_status_bar => device.shows_status_bar,
            bar => BarSummary::new(&device.widgets()).await?,
        },
    ))
}

/// A screen from the builder.
#[laravel::input]
#[validate(authenticated)]
pub struct ScreenInput {
    #[validate(max_length(60))]
    name: Option<String>,
    #[validate(required)]
    pub layout: Layout,
    #[serde(default)]
    #[validate(max_items(4))]
    slots: Vec<SlotInput>,
    look: Option<LookInput>,
    /// The device's status bar, if it changed. Every other screen shows it too.
    pub status_bar: Option<StatusBarInput>,
}

#[laravel::input]
pub struct SlotInput {
    /// Missing until someone chooses one.
    plugin: Option<String>,
    /// The key it had, so that its webhook keeps its address.
    key: Option<String>,
    /// How many seconds to keep its data, from 5 minutes to a day.
    #[validate(between(300, 86_400))]
    refresh: Option<i32>,
    /// Missing for the defaults.
    settings: Option<HashMap<String, Value>>,
}

/// What to do differently from the device. Anything that's missing follows its settings.
#[laravel::input]
pub struct LookInput {
    bit_depth: Option<i32>,
    text_scale: Option<TextScale>,
    is_dark: Option<bool>,
    shows_status_bar: Option<bool>,
}

impl ScreenInput {
    pub fn look(&self) -> Look {
        self.look.as_ref().map_or_else(Look::default, |look| Look {
            bit_depth: look.bit_depth,
            text_scale: look.text_scale,
            is_dark: look.is_dark,
            shows_status_bar: look.shows_status_bar,
        })
    }

    /// What goes in each part, given what was there, and what's wrong with their settings.
    pub async fn slots(&self, current: &[Slot]) -> laravel::Result<(Vec<Slot>, Vec<(String, String)>)> {
        let mut slots: Vec<Slot> = Vec::new();
        let mut errors = Vec::new();

        for (index, input) in self.slots.iter().enumerate() {
            let mut slot = Slot {
                refresh: input.refresh,
                ..Slot::new(input.plugin.clone().unwrap_or_default())
            };
            let existing = current
                .iter()
                .find(|other| other.key.is_some() && other.key == input.key && other.plugin == slot.plugin)
                .filter(|other| slots.iter().all(|slot| slot.key != other.key));
            if let Some(existing) = existing {
                slot.key = existing.key.clone();
            }

            match (plugins::settings(&slot.plugin).await?, &input.settings) {
                (Some(settings), Some(input)) => {
                    let (choices, problems) = settings.parse(input);
                    slot.choices = choices;
                    errors.extend(
                        problems
                            .into_iter()
                            .map(|(name, message)| (format!("slots.{index}.settings.{name}"), message)),
                    );
                }
                (Some(_), None) => {}
                // A plugin that can't be read keeps what was chosen before...
                (None, _) => {
                    if let Some(existing) = existing {
                        slot.choices = existing.choices.clone();
                    }
                }
            }
            slots.push(slot);
        }

        Ok((slots, errors))
    }

    /// Its slots and the status bar, once everything about them can be saved.
    async fn checked(&self, device: &Device, current: &[Slot]) -> laravel::Result<(Vec<Slot>, StatusBar)> {
        if self.slots.len() != self.layout.slot_count() || self.slots.iter().any(|slot| slot.plugin.is_none()) {
            invalid!(slots => "Choose a plugin for each part of the screen.");
        }
        if self
            .look()
            .bit_depth
            .is_some_and(|depth| !device.bit_depths().contains(&depth))
        {
            invalid!("look.bit_depth" => "This device can't show that many grays.");
        }

        let (slots, mut problems) = self.slots(current).await?;
        let mut bar = device.widgets();
        if let Some(input) = &self.status_bar {
            let (changed, bar_problems) = input.bar(&bar).await?;
            bar = changed;
            problems.extend(bar_problems);
        }
        let (screens, _) = plugins::by_use().await?;
        // One whose file has gone can stay until someone takes it out...
        let is_known = |slot: &Slot| {
            screens.contains(&slot.plugin) || current.iter().any(|existing| existing.plugin == slot.plugin)
        };
        if !slots.iter().all(is_known) {
            invalid!(slots => "Choose plugins from the list.");
        }
        if !problems.is_empty() {
            let mut errors = InvalidInput::new();
            for (field, message) in problems {
                errors.add(field, message);
            }
            return Err(errors.into());
        }

        Ok((slots, bar))
    }
}

pub async fn store(mut device: Device, Valid(form): Valid<ScreenInput>) -> laravel::Result<Redirect> {
    let (slots, bar) = form.checked(&device, &[]).await?;
    let look = form.look();
    db::transaction(async |_| {
        save_bar(&mut device, bar).await?;
        let mut item = device.add_to_playlist(form.layout, slots).await?;
        update!(item {
            name: form.name.filter(|name| !name.is_empty()),
            look: look
        })
        .await
    })
    .await?;

    Ok(Redirect::to(format!("/devices/{}/playlist", device.friendly_id)))
}

async fn save_bar(device: &mut Device, bar: StatusBar) -> laravel::Result<()> {
    if bar != device.widgets() {
        update!(device { status_bar: bar }).await?;
    }

    Ok(())
}

pub async fn update(
    mut device: Device,
    mut item: PlaylistItem,
    Valid(form): Valid<ScreenInput>,
) -> laravel::Result<Redirect> {
    let (slots, bar) = form.checked(&device, &item.slots).await?;
    let look = form.look();
    db::transaction(async |_| {
        save_bar(&mut device, bar).await?;
        update!(item {
            name: form.name.filter(|name| !name.is_empty()),
            layout: form.layout,
            slots: slots,
            look: look
        })
        .await
    })
    .await?;
    Webhook::prune().await?;

    Ok(Redirect::back())
}

pub async fn destroy(_device: Device, item: PlaylistItem) -> laravel::Result<Redirect> {
    item.delete().await?;
    Webhook::prune().await?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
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
