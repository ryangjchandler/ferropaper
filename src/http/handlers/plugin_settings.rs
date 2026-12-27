use std::collections::HashMap;

use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::models::{Device, PluginSetting};
use crate::plugins;

#[laravel::input]
#[validate(anyone)]
pub struct UpdatePluginSettings {
    settings: HashMap<String, Option<String>>,
}

pub async fn update(
    device: Device,
    Params((_, plugin)): Params<(String, String)>,
    Valid(form): Valid<UpdatePluginSettings>,
) -> laravel::Result<Redirect> {
    let settings = plugins::settings(&plugin).await?.or_abort(404)?;

    let choices = match settings.parse(&form.settings) {
        Ok(choices) => choices,
        Err(problems) => {
            let mut errors = InvalidInput::new();
            for (name, message) in problems {
                errors.add(format!("settings.{name}"), message);
            }

            return Err(errors.into());
        }
    };

    PluginSetting::update_or_create(
        PluginSetting::device_id.eq(device.id) & PluginSetting::plugin.eq(plugin),
        create!(PluginSetting { choices, .. }),
    )
    .await?;

    Ok(Redirect::back())
}
