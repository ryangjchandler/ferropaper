use std::path::PathBuf;

use laravel::console::{Console, command};
use laravel::task;

use crate::plugins::{Draft, Drawing, Execution, Message};
use crate::screen::{self, Canvas, Part};
use crate::status_bar::{Readings, StatusBar};

/// A whole TRMNL screen, its left or right half, its top or bottom half, and a quarter.
const SIZES: [(u32, u32); 4] = [(800, 480), (400, 480), (800, 240), (400, 240)];

/// Run a plugin's file and save what it draws, with its errors and console output.
///
/// It can contact every host the file asks for, and use secrets in PLUGIN_ environment variables.
#[command("plugin:preview")]
async fn preview_plugin(
    /// The plugin's .tsx or .jsx file, which can be anywhere.
    file: PathBuf,
    /// Draw only this size, such as 800x480, instead of all four that a TRMNL has. This can be repeated.
    #[arg(long, value_parser = parse_size)]
    size: Vec<(u32, u32)>,
    /// Draw its status bar widget instead.
    #[arg(long, conflicts_with_all = ["size", "page"])]
    widget: bool,
    /// Which page to draw.
    #[arg(long, default_value_t = 1)]
    page: u32,
    /// Choose a setting, such as city=Leeds. Put commas between the values of a list. This can be repeated.
    #[arg(long = "set", value_name = "NAME=VALUE", value_parser = parse_choice)]
    choices: Vec<(String, String)>,
    /// A file with what its webhook was sent: the JSON inside `merge_variables`, or an image.
    #[arg(long, value_name = "FILE")]
    webhook: Option<PathBuf>,
    /// Print what its `data` function returned.
    #[arg(long)]
    data: bool,
    /// The folder for the images. The default is a temporary one.
    #[arg(long, value_name = "FOLDER")]
    output: Option<PathBuf>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some((filename, name)) = file
        .file_name()
        .and_then(|filename| filename.to_str())
        .and_then(|filename| {
            Some((
                filename,
                filename.strip_suffix(".tsx").or(filename.strip_suffix(".jsx"))?,
            ))
        })
    else {
        console.error("A plugin's file ends in .tsx or .jsx.");

        return Ok(1);
    };
    let source = match tokio::fs::read_to_string(&file).await {
        Ok(source) => source,
        Err(error) => {
            console.error(format!("{}: {error}", file.display()));

            return Ok(1);
        }
    };
    let webhook = match webhook {
        Some(file) => Some(tokio::fs::read(file).await?),
        None => None,
    };
    let output = output.unwrap_or_else(|| std::env::temp_dir().join("ferropaper"));
    tokio::fs::create_dir_all(&output).await?;

    let draft = Draft {
        filename,
        source: &source,
        choices: &choices,
        webhook: webhook.as_deref(),
    };
    let readings = widget.then_some(&Readings::EXAMPLE);
    let sizes = match (widget, size.is_empty()) {
        (true, _) => vec![StatusBar::widget_size(Canvas::default().width)],
        (false, true) => SIZES.to_vec(),
        (false, false) => size,
    };
    let mut has_failed = false;

    for (index, (width, height)) in sizes.into_iter().enumerate() {
        let label = if widget {
            "widget".to_owned()
        } else {
            format!("{width}x{height}")
        };
        let Execution {
            drawing,
            has_page,
            width: drawn_width,
            data: returned,
            messages,
            took,
            ..
        } = draft.run((width, height), page, readings).await?;

        match drawing {
            Ok(Drawing::Elements(_)) if widget && drawn_width == 0 => {
                console.line(format!("{label}: nothing to show"));
            }
            Ok(Drawing::Elements(elements)) => {
                let width = if widget { drawn_width } else { width };
                let canvas = Canvas {
                    width,
                    height,
                    ..Canvas::default()
                };
                let part = Part {
                    x: 0,
                    y: 0,
                    width,
                    height,
                    elements,
                };
                let image = task::spawn_blocking(move || screen::render(&canvas, &[part])).await??;
                let path = output.join(format!("{name}-{label}.png"));
                tokio::fs::write(&path, image).await?;

                let note = if page > 1 && !has_page {
                    ", its last page because it has fewer"
                } else {
                    ""
                };
                console.line(format!("{label}: {} ({} ms{note})", path.display(), took.as_millis()));
            }
            Ok(Drawing::Skipped(reason)) => console.line(format!("{label}: skipped: {reason}")),
            Err(message) => {
                console.error(format!("{label}: {message}"));
                has_failed = true;
            }
        }
        for Message { level, text } in messages {
            console.line(format!("  console.{level}: {text}"));
        }
        if let Some(returned) = returned.filter(|_| data && index == 0) {
            console.line(serde_json::to_string_pretty(&returned)?);
        }
    }

    Ok(has_failed.into())
}

fn parse_size(text: &str) -> Result<(u32, u32), String> {
    text.split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .filter(|(width, height)| (1..=4096).contains(width) && (1..=4096).contains(height))
        .ok_or_else(|| "write it like 800x480".to_owned())
}

fn parse_choice(text: &str) -> Result<(String, String), String> {
    text.split_once('=')
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .ok_or_else(|| "write it like city=Leeds".to_owned())
}
