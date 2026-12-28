use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Device, Look, PlaylistItem, TextScale};

/// What to do differently from the device. Anything that's missing follows its settings.
#[laravel::input]
#[validate(anyone)]
pub struct UpdateLook {
    bit_depth: Option<i32>,
    text_scale: Option<TextScale>,
    is_dark: Option<bool>,
    shows_status_bar: Option<bool>,
}

pub async fn update(
    device: Device,
    mut item: PlaylistItem,
    Valid(form): Valid<UpdateLook>,
) -> laravel::Result<Redirect> {
    if form
        .bit_depth
        .is_some_and(|depth| !device.bit_depths().contains(&depth))
    {
        invalid!(bit_depth => "This device can't show that many grays.");
    }

    update!(item {
        look: Look {
            bit_depth: form.bit_depth,
            text_scale: form.text_scale,
            is_dark: form.is_dark,
            shows_status_bar: form.shows_status_bar,
        }
    })
    .await?;

    Ok(Redirect::back())
}
