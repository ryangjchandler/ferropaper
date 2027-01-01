use laravel::model::update;
use laravel::prelude::*;
use laravel::time::civil::Time;

use crate::models::Device;

#[laravel::input(fills = Device)]
#[validate(authenticated)]
pub struct UpdateQuietHours {
    #[validate(required, label = "start time")]
    quiet_from: Time,
    #[validate(
        required,
        different(quiet_from).message("Choose an end time that isn't the start time."),
        label = "end time"
    )]
    quiet_until: Time,
}

pub async fn update(mut device: Device, Valid(form): Valid<UpdateQuietHours>) -> laravel::Result<Redirect> {
    update!(device { ..form }).await?;

    Ok(Redirect::back())
}

pub async fn destroy(mut device: Device) -> laravel::Result<Redirect> {
    update!(device {
        quiet_from: None,
        quiet_until: None,
    })
    .await?;

    Ok(Redirect::back())
}
