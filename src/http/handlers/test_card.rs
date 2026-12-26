use laravel::prelude::*;
use laravel::task;

use crate::test_card;

pub async fn show() -> laravel::Result<Response> {
    let image = task::spawn_blocking(test_card::render).await??;

    Ok(image.with_header("content-type", "image/png"))
}
