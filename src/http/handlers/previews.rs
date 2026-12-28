use std::collections::BTreeMap;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::playlist_items::ScreenInput;
use crate::http::handlers::status_bars::StatusBarInput;
use crate::models::{Device, Layout, PlaylistItem, Slot};
use crate::playlist::{Drawn, Problem};
use crate::screen::Canvas;
use crate::status_bar::{self, PlacedWidget, StatusBar};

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
    /// A data URL, or nothing when there's nothing to show.
    image: Option<String>,
    /// In the image's pixels.
    width: u32,
    height: u32,
    /// How much of the top is the status bar.
    bar_height: u32,
    /// The left edge and the width of each widget that shows, in percent, by its place, such as `left.0`.
    widgets: BTreeMap<String, (f32, f32)>,
    /// By place too, where the first part of a screen is `slots.0`.
    problems: BTreeMap<String, Problem>,
    /// What's wrong with its settings. It's drawn with their defaults instead.
    errors: BTreeMap<String, String>,
}

impl DraftPreview {
    fn new(drawn: Drawn, canvas: Canvas, bar_height: u32, errors: Vec<(String, String)>) -> Self {
        let percent = |x: u32| x as f32 / canvas.size().0 as f32 * 100.0;

        Self {
            image: drawn.image.map(data_url),
            width: canvas.width,
            height: canvas.height,
            bar_height,
            widgets: drawn
                .widgets
                .into_iter()
                .map(|PlacedWidget { place, x, width }| (place, (percent(x), percent(width))))
                .collect(),
            problems: drawn.problems.into_iter().collect(),
            errors: errors.into_iter().collect(),
        }
    }
}

/// Draw a screen from the builder, with its status bar.
pub async fn screen(mut device: Device, Valid(form): Valid<ScreenInput>) -> laravel::Result<Json<DraftPreview>> {
    // The builder can be open on any of its screens, and shows what was sent to their webhooks...
    let saved: Vec<Slot> = device
        .playlist()
        .await?
        .into_iter()
        .flat_map(|item| item.slots.0)
        .collect();
    let (slots, mut errors) = form.slots(&saved).await?;
    if let Some(input) = &form.status_bar {
        let (bar, bar_errors) = input.bar(&device.widgets()).await?;
        device.status_bar = Some(bar);
        errors.extend(bar_errors);
    }

    let look = form.look();
    let mut canvas = device.canvas_like(look).upright();
    // An empty bar takes no room on the device, but someone could be about to fill it...
    if look.shows_status_bar.unwrap_or(device.shows_status_bar) {
        canvas.bar_height = status_bar::HEIGHT;
    }
    let mut drawn = PlaylistItem::draw_slots(form.layout, &slots, Some(&device), canvas, 1).await?;
    // The device would move on from a screen with nothing to show, but here its bar is still being built...
    if drawn.image.is_none() && canvas.bar_height > 0 {
        let mut bar = device.widgets().preview(&device.readings(), canvas).await?;
        bar.problems.extend(drawn.problems);
        drawn = bar;
    }
    let bar_height = (canvas.bar_height as f32 * canvas.scale).round() as u32;

    Ok(Json(DraftPreview::new(drawn, canvas, bar_height, errors)))
}

/// Draw a status bar from its editor.
pub async fn status_bar(device: Device, Valid(form): Valid<StatusBarInput>) -> laravel::Result<Json<DraftPreview>> {
    let (bar, errors) = form.bar(&device.widgets()).await?;
    let canvas = StatusBar::strip(device.canvas());
    let drawn = bar.preview(&device.readings(), canvas).await?;

    Ok(Json(DraftPreview::new(drawn, canvas, canvas.height, errors)))
}

fn data_url(image: Vec<u8>) -> String {
    format!("data:image/png;base64,{}", BASE64_STANDARD.encode(image))
}

fn png(image: Vec<u8>) -> laravel::Result<Response> {
    Ok(image.with_header("content-type", "image/png"))
}
