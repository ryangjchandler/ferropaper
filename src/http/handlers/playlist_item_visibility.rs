use laravel::model::update;
use laravel::prelude::*;

use crate::models::{Device, PlaylistItem};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateVisibility {
    is_hidden: bool,
}

pub async fn update(
    _device: Device,
    mut item: PlaylistItem,
    Valid(form): Valid<UpdateVisibility>,
) -> laravel::Result<Redirect> {
    update!(item {
        is_hidden: form.is_hidden
    })
    .await?;

    Ok(Redirect::back())
}
