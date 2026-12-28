use std::collections::HashMap;

use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use serde_json::Value;

use crate::models::{Device, Slot};
use crate::plugins;
use crate::status_bar::StatusBar;

/// Every widget on each side, from left to right.
#[laravel::input]
#[validate(anyone)]
pub struct UpdateStatusBar {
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

pub async fn update(mut device: Device, Valid(form): Valid<UpdateStatusBar>) -> laravel::Result<Redirect> {
    let current = device.widgets();
    let (_, widgets) = plugins::by_use().await?;
    let mut bar = StatusBar {
        left: Vec::new(),
        right: Vec::new(),
    };
    let mut errors = InvalidInput::new();
    let mut is_valid = true;

    for (side, inputs, slots) in [
        ("left", form.left, &mut bar.left),
        ("right", form.right, &mut bar.right),
    ] {
        for (
            index,
            Widget {
                plugin,
                settings: input,
            },
        ) in inputs.into_iter().enumerate()
        {
            let existing = current.widgets().find(|widget| widget.plugin == plugin);
            // One whose file has gone can stay until someone takes it out...
            if !widgets.contains(&plugin) && existing.is_none() {
                invalid!(left => "Choose widgets from the list.");
            }

            let mut slot = StatusBar::widget(&plugin);
            match (plugins::settings(&plugin).await?, input) {
                (Some(settings), Some(input)) => match settings.parse(&input) {
                    Ok(choices) => slot.choices = choices,
                    Err(problems) => {
                        is_valid = false;
                        for (name, message) in problems {
                            errors.add(format!("{side}.{index}.settings.{name}"), message);
                        }
                    }
                },
                (Some(_), None) => {}
                // ...and keeps what was chosen, in case the file comes back.
                (None, _) => slot.choices = existing.map(|Slot { choices, .. }| choices.clone()).unwrap_or_default(),
            }
            slots.push(slot);
        }
    }
    if !is_valid {
        return Err(errors.into());
    }

    update!(device { status_bar: bar }).await?;

    Ok(Redirect::back())
}
