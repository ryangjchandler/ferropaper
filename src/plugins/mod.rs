mod access;
mod compiler;
mod engine;
mod layout;

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use laravel::prelude::*;
use laravel::{cache, task};
use serde::Deserialize;
use serde_json::{Value, json};

pub use access::{Access, Secret};

use crate::config::display::Display;
use crate::screen::{self, HEIGHT, WIDTH};

/// How long to wait before asking for data again after a plugin fails to get it.
const RETRY_SECONDS: i64 = 60;

#[derive(Debug, Deserialize)]
struct Fetched {
    data: Value,
    refresh: f64,
}

/// Run the named plugin and draw its screen as a PNG.
///
/// The inner error is the plugin's fault, and is written for whoever is editing it.
pub async fn render(name: &str) -> laravel::Result<Result<Vec<u8>, String>> {
    match read(name).await? {
        Some((filename, source)) => match Access::load(name).await? {
            Ok(access) => draw(filename, source, access).await,
            Err(message) => Ok(Err(message)),
        },
        None => Ok(Err(format!("There is no plugins/{name}.jsx or plugins/{name}.tsx"))),
    }
}

/// Run a plugin's source code and draw its screen as a PNG.
pub async fn draw(filename: String, source: String, access: Access) -> laravel::Result<Result<Vec<u8>, String>> {
    let timezone = laravel::config().section::<Display>().timezone.clone();
    let screen = json!({ "width": WIDTH, "height": HEIGHT, "timezone": timezone }).to_string();

    // Editing a plugin or what it may do changes its key, so it never sees data that was stored before...
    let mut hasher = DefaultHasher::new();
    (&filename, &source, &timezone, &access.hosts).hash(&mut hasher);
    for Secret { name, host, value } in &access.secrets {
        (name, host, value.is_some()).hash(&mut hasher);
    }
    let key = format!("plugin:{:016x}", hasher.finish());

    let cached: Option<Result<Value, String>> = cache::get(&key).await?;

    let access = Arc::new(access);
    let drawn = task::spawn_blocking(move || {
        let plugin = match compiler::compile(&filename, &source) {
            Ok(plugin) => plugin,
            Err(message) => return (Err(message), None),
        };
        let call = |function, data: &str| engine::call(&filename, &plugin, &access, function, &timezone, &screen, data);

        let (data, lifetime) = match cached {
            Some(data) => (data, None),
            None => match call("__data", "null") {
                Ok(json) => match serde_json::from_str::<Fetched>(&json) {
                    Ok(fetched) => (Ok(fetched.data), Some(fetched.refresh.ceil() as i64)),
                    Err(error) => (Err(format!("{filename}: {error}")), Some(RETRY_SECONDS)),
                },
                Err(message) => (Err(message), Some(RETRY_SECONDS)),
            },
        };

        let image = data.clone().and_then(|data| {
            let json = call("__render", &data.to_string())?;

            serde_json::from_str::<Vec<layout::Node>>(&json)
                .map_err(|error| error.to_string())
                .and_then(|nodes| layout::to_svg(&nodes))
                .and_then(|svg| screen::render(&svg).map_err(|error| error.to_string()))
                .map_err(|message| format!("{filename}: {message}"))
        });

        (image, lifetime.map(|lifetime| (data, lifetime)))
    })
    .await?;

    let (image, fresh) = drawn;
    if let Some((data, lifetime)) = fresh {
        cache::put(&key, data, lifetime.seconds()).await?;
    }

    Ok(image)
}

/// The names of every plugin in `plugins/`, in alphabetical order.
pub async fn names() -> laravel::Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    let mut files = tokio::fs::read_dir(laravel::config().app.base_path.join("plugins")).await?;

    while let Some(file) = files.next_entry().await? {
        let filename = file.file_name();

        if let Some((name, "jsx" | "tsx")) = filename.to_str().and_then(|filename| filename.rsplit_once('.'))
            && is_name(name)
        {
            names.insert(name.to_owned());
        }
    }

    Ok(names)
}

fn is_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

async fn read(name: &str) -> laravel::Result<Option<(String, String)>> {
    if !is_name(name) {
        return Ok(None);
    }

    for extension in ["jsx", "tsx"] {
        let filename = format!("{name}.{extension}");
        let path = laravel::config().app.base_path.join("plugins").join(&filename);

        match tokio::fs::read_to_string(path).await {
            Ok(source) => return Ok(Some((filename, source))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }

    Ok(None)
}
