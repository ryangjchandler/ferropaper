use laravel::model::update;
use laravel::prelude::*;

use crate::models::Device;

#[laravel::input(fills = Device)]
#[validate(authenticated)]
pub struct UpdateRefreshRate {
    /// In seconds, from a minute to a day.
    #[validate(required, between(60, 86_400))]
    refresh_rate: i32,
}

pub async fn update(mut device: Device, Valid(form): Valid<UpdateRefreshRate>) -> laravel::Result<Redirect> {
    update!(device { ..form }).await?;

    Ok(Redirect::back())
}
