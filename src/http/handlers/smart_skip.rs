use laravel::model::update;
use laravel::prelude::*;

use crate::models::Device;

#[laravel::input(fills = Device)]
#[validate(authenticated)]
pub struct UpdateSmartSkip {
    /// `None` to never skip a screen.
    #[validate(between(1, 7))]
    stale_after_days: Option<i32>,
}

pub async fn update(mut device: Device, Valid(form): Valid<UpdateSmartSkip>) -> laravel::Result<Redirect> {
    update!(device { ..form }).await?;

    Ok(Redirect::back())
}
