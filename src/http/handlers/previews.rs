use laravel::prelude::*;

use crate::models::{Device, Layout, PlaylistItem, Slot};
use crate::screen::Canvas;

#[laravel::query]
pub struct Preview {
    /// The layout to draw the plugin in, where it fills the first part.
    layout: Option<Layout>,
}

/// Draw what a plugin would show now, with its default settings and without sending it to a device.
pub async fn show(Params(plugin): Params<String>, Query(query): Query<Preview>) -> laravel::Result<Response> {
    let layout = query.layout.unwrap_or(Layout::Full);
    let (image, _) = PlaylistItem::draw_slots(layout, &[Slot::new(plugin)], Canvas::default()).await?;

    png(image.or_abort(404)?)
}

/// Draw what a playlist item would show now.
pub async fn item(device: Device, item: PlaylistItem) -> laravel::Result<Response> {
    let (image, _) = item.draw(device.canvas()).await?;

    png(image.or_abort(404)?)
}

fn png(image: Vec<u8>) -> laravel::Result<Response> {
    Ok(image.with_header("content-type", "image/png"))
}
