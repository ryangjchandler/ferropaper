use laravel::prelude::*;
use serde_json::Value;

use crate::plugins;

/// Draw what a plugin would show now, with its default settings and without sending it to a device.
pub async fn show(Params(plugin): Params<String>) -> laravel::Result<Response> {
    let image = plugins::render(&plugin, &Value::Null).await?.ok().or_abort(404)?;

    Ok(image.with_header("content-type", "image/png"))
}
