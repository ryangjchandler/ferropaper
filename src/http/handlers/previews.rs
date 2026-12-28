use std::collections::BTreeMap;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::playlist_items::ScreenInput;
use crate::http::handlers::status_bars::UpdateStatusBar;
use crate::models::{Device, Layout, PlaylistItem, Slot};
use crate::playlist::Problem;
use crate::screen::Canvas;
use crate::status_bar;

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

/// Something that hasn't been saved, as the device would show it.
#[derive(Serialize)]
pub struct DraftPreview {
    /// A data URL, or nothing when no part has anything to show.
    image: Option<String>,
    /// In the image's pixels.
    width: u32,
    height: u32,
    /// How much of the top is the status bar.
    bar_height: u32,
    problems: Vec<Problem>,
    /// What's wrong with its settings. It's drawn with their defaults instead.
    errors: BTreeMap<String, String>,
}

/// Draw a screen from the builder.
pub async fn screen(device: Device, Valid(form): Valid<ScreenInput>) -> laravel::Result<Json<DraftPreview>> {
    // The builder can be open on any of its screens, and shows what was sent to their webhooks...
    let saved: Vec<Slot> = device
        .playlist()
        .await?
        .into_iter()
        .flat_map(|item| item.slots.0)
        .collect();
    let (slots, errors) = form.slots(&saved).await?;
    let canvas = device.canvas_like(form.look()).upright();
    let drawn = PlaylistItem::draw_slots(form.layout, &slots, Some(&device), canvas, 1).await?;

    Ok(Json(DraftPreview {
        image: drawn.image.map(data_url),
        width: canvas.width,
        height: canvas.height,
        bar_height: (canvas.bar_height as f32 * canvas.scale).round() as u32,
        problems: drawn.problems,
        errors: errors.into_iter().collect(),
    }))
}

/// Draw a status bar from its editor.
pub async fn status_bar(device: Device, Valid(form): Valid<UpdateStatusBar>) -> laravel::Result<Json<DraftPreview>> {
    let (bar, errors) = form.bar(&device.widgets()).await?;
    let canvas = device.canvas().upright();
    let height = (status_bar::HEIGHT as f32 * canvas.scale).round() as u32;
    let (image, problems) = bar.preview(&device.readings(), canvas).await?;

    Ok(Json(DraftPreview {
        image: Some(data_url(image)),
        width: canvas.width,
        height,
        bar_height: height,
        problems,
        errors: errors.into_iter().collect(),
    }))
}

fn data_url(image: Vec<u8>) -> String {
    format!("data:image/png;base64,{}", BASE64_STANDARD.encode(image))
}

fn png(image: Vec<u8>) -> laravel::Result<Response> {
    Ok(image.with_header("content-type", "image/png"))
}
