use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::Device;
use crate::plugins;

#[laravel::input]
#[validate(anyone)]
pub struct UpdatePlugin {
    #[validate(required)]
    plugin: String,
}

pub async fn update(mut device: Device, Valid(form): Valid<UpdatePlugin>) -> laravel::Result<Redirect> {
    if !plugins::names().await?.contains(&form.plugin) {
        invalid!(plugin => "Choose a plugin from the plugins folder.");
    }

    update!(device { plugin: form.plugin }).await?;

    Ok(Redirect::back())
}
