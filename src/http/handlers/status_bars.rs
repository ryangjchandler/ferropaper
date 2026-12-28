use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::Device;
use crate::plugins;
use crate::status_bar::StatusBar;

/// The plugins whose widgets go on each side, from left to right.
#[laravel::input]
#[validate(anyone)]
pub struct UpdateStatusBar {
    #[serde(default)]
    #[validate(max_items(6))]
    left: Vec<String>,
    #[serde(default)]
    #[validate(max_items(6))]
    right: Vec<String>,
}

pub async fn update(mut device: Device, Valid(form): Valid<UpdateStatusBar>) -> laravel::Result<Redirect> {
    let bar = StatusBar {
        left: form.left,
        right: form.right,
    };
    let current = device.widgets();
    let (_, widgets) = plugins::by_use().await?;
    // One whose file has gone can stay until someone takes it out...
    if bar
        .plugins()
        .any(|plugin| !widgets.contains(plugin) && !current.plugins().any(|name| name == plugin))
    {
        invalid!(left => "Choose widgets from the list.");
    }

    update!(device { status_bar: bar }).await?;

    Ok(Redirect::back())
}
