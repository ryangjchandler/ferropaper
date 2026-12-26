use laravel::config::Section;
use laravel::prelude::*;
use laravel::task;

use crate::clock::Clock;
use crate::config::display::Display;

pub async fn show(Params(timestamp): Params<i64>, display: Section<Display>) -> laravel::Result<Response> {
    let clock = Clock::at(timestamp).or_abort(404)?;
    let timezone = display.timezone.clone();
    let image = task::spawn_blocking(move || clock.render(&timezone)).await??;

    Ok(image.with_header("content-type", "image/png"))
}
