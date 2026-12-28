use laravel::prelude::*;

use crate::models::{Device, Layout, PlaylistItem, Slot};
use crate::screen::Canvas;

#[laravel::query]
pub struct Preview {
    /// The layout to draw the plugin in, where it fills the first part.
    layout: Option<Layout>,
    page: Option<u32>,
}

/// Draw what a plugin would show now, with its default settings and without sending it to a device.
pub async fn show(Params(plugin): Params<String>, Query(query): Query<Preview>) -> laravel::Result<Response> {
    let layout = query.layout.unwrap_or(Layout::Full);
    let drawn = PlaylistItem::draw_slots(
        layout,
        &[Slot::new(plugin)],
        None,
        Canvas::default(),
        query.page.unwrap_or(1),
    )
    .await?;

    png(drawn.image.or_abort(404)?)
}

/// Draw what a playlist item would show now.
pub async fn item(device: Device, item: PlaylistItem) -> laravel::Result<Response> {
    let drawn = item.draw(&device, device.canvas_for(&item).upright(), 1).await?;

    png(drawn.image.or_abort(404)?)
}

fn png(image: Vec<u8>) -> laravel::Result<Response> {
    Ok(image.with_header("content-type", "image/png"))
}
