use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::models::{Device, Slot};
use crate::plugins;
use crate::status_bar::StatusBar;

/// Every widget on each side, from left to right.
#[laravel::input]
#[validate(authenticated)]
pub struct StatusBarInput {
    #[serde(default)]
    #[validate(max_items(6))]
    left: Vec<Widget>,
    #[serde(default)]
    #[validate(max_items(6))]
    right: Vec<Widget>,
}

#[laravel::input]
pub struct Widget {
    plugin: String,
    /// Missing for one that was just added, or whose plugin can't be read.
    settings: Option<HashMap<String, Value>>,
}

/// A widget as the editor shows it.
#[derive(Serialize)]
pub struct WidgetSummary {
    plugin: String,
    /// Missing when the plugin can't be read.
    settings: Option<Map<String, Value>>,
}

/// Both sides, as the editor shows them.
#[derive(Serialize)]
pub struct BarSummary {
    left: Vec<WidgetSummary>,
    right: Vec<WidgetSummary>,
}

impl BarSummary {
    pub async fn new(bar: &StatusBar) -> laravel::Result<Self> {
        Ok(Self {
            left: summarize(&bar.left).await?,
            right: summarize(&bar.right).await?,
        })
    }
}

pub async fn show(device: Device) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Devices/StatusBar",
        props! {
            device => device.label(),
            shows_status_bar => device.shows_status_bar,
            bar => BarSummary::new(&device.widgets()).await?,
            catalogue => plugins::catalogue().await?,
        },
    ))
}

async fn summarize(widgets: &[Slot]) -> laravel::Result<Vec<WidgetSummary>> {
    let mut summaries = Vec::new();
    for Slot { plugin, choices, .. } in widgets {
        summaries.push(WidgetSummary {
            plugin: plugin.clone(),
            settings: plugins::settings(plugin)
                .await?
                .map(|settings| settings.values(choices)),
        });
    }

    Ok(summaries)
}

impl StatusBarInput {
    /// The bar these make, given what's there now, and what's wrong with their settings.
    pub async fn bar(&self, current: &StatusBar) -> laravel::Result<(StatusBar, Vec<(String, String)>)> {
        let (_, widgets) = plugins::by_use().await?;
        let mut bar = StatusBar {
            left: Vec::new(),
            right: Vec::new(),
        };
        let mut errors = Vec::new();

        for (side, inputs, slots) in [
            ("left", &self.left, &mut bar.left),
            ("right", &self.right, &mut bar.right),
        ] {
            for (
                index,
                Widget {
                    plugin,
                    settings: input,
                },
            ) in inputs.iter().enumerate()
            {
                let existing = current.widgets().find(|widget| widget.plugin == *plugin);
                // One whose file has gone can stay until someone takes it out...
                if !widgets.contains(plugin) && existing.is_none() {
                    invalid!(left => "Choose widgets from the list.");
                }

                let mut slot = StatusBar::widget(plugin);
                match (plugins::settings(plugin).await?, input) {
                    (Some(settings), Some(input)) => {
                        let (choices, problems) = settings.parse(input);
                        slot.choices = choices;
                        errors.extend(
                            problems
                                .into_iter()
                                .map(|(name, message)| (format!("{side}.{index}.settings.{name}"), message)),
                        );
                    }
                    (Some(_), None) => {}
                    // ...and keeps what was chosen, in case the file comes back.
                    (None, _) => {
                        slot.choices = existing.map(|Slot { choices, .. }| choices.clone()).unwrap_or_default()
                    }
                }
                slots.push(slot);
            }
        }

        Ok((bar, errors))
    }
}

pub async fn update(mut device: Device, Valid(form): Valid<StatusBarInput>) -> laravel::Result<Redirect> {
    let (bar, problems) = form.bar(&device.widgets()).await?;
    if !problems.is_empty() {
        let mut errors = InvalidInput::new();
        for (field, message) in problems {
            errors.add(field, message);
        }
        return Err(errors.into());
    }

    update!(device { status_bar: bar }).await?;

    Ok(Redirect::back())
}
