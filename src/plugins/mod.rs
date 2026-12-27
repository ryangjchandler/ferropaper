mod access;
mod compiler;
mod engine;
mod layout;
mod network;
mod permissions;
mod settings;

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use laravel::model::create;
use laravel::prelude::*;
use laravel::{cache, task};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub use access::{Access, Secret};
pub use permissions::Permissions;
pub use settings::{SettingSummary, Settings};

use crate::config::display::Display;
use crate::models::{PluginApproval, PluginSetting};
use crate::screen::{self, HEIGHT, WIDTH};

/// How long to wait before asking for data again after a plugin fails to get it.
const RETRY_SECONDS: i64 = 60;

#[derive(Debug, Deserialize)]
struct Fetched {
    data: Value,
    refresh: f64,
}

/// What a plugin asks to do that it isn't allowed to yet.
#[derive(Serialize)]
pub struct PermissionRequest {
    /// Everything it asks for, to send back when allowing it.
    request: String,
    hosts: Vec<RequestedHost>,
    secrets: Vec<RequestedSecret>,
}

#[derive(Serialize)]
struct RequestedHost {
    host: String,
    /// Whether this wasn't part of what the plugin was allowed before.
    is_new: bool,
}

#[derive(Serialize)]
struct RequestedSecret {
    name: String,
    host: String,
    is_new: bool,
}

/// Run the named plugin with what was chosen for its settings, and draw its screen as a PNG.
///
/// The inner error is the plugin's fault, and is written for whoever is editing it.
pub async fn render(name: &str, choices: &Value) -> laravel::Result<Result<Vec<u8>, String>> {
    match read(name).await? {
        Some((filename, source)) => {
            let requested = match Permissions::requested(&filename, &source) {
                Ok(requested) => requested,
                Err(message) => return Ok(Err(message)),
            };
            if !allowed(name).await?.unwrap_or_default().cover(&requested) {
                return Ok(Err(format!(
                    "{filename}: Allow this plugin's permissions on the home page"
                )));
            }

            let settings = match Settings::declared(&filename, &source) {
                Ok(settings) => settings.values(choices),
                Err(message) => return Ok(Err(message)),
            };

            draw(filename, source, Access::new(requested), settings).await
        }
        None => Ok(Err(format!("There is no plugins/{name}.jsx or plugins/{name}.tsx"))),
    }
}

/// The named plugin's settings, or `None` if they can't be read.
pub async fn settings(name: &str) -> laravel::Result<Option<Settings>> {
    Ok(read(name)
        .await?
        .and_then(|(filename, source)| Settings::declared(&filename, &source).ok()))
}

/// What was chosen for the named plugin's settings on a device.
pub async fn choices(device_id: u64, name: &str) -> laravel::Result<Value> {
    let setting = PluginSetting::query()
        .filter(PluginSetting::device_id.eq(device_id) & PluginSetting::plugin.eq(name))
        .first()
        .await?;

    Ok(setting.map(|setting| setting.choices).unwrap_or_default())
}

/// What the named plugin needs permission for before it can run, if anything.
pub async fn permission_request(name: &str) -> laravel::Result<Option<PermissionRequest>> {
    let Some(requested) = requested(name).await? else {
        return Ok(None);
    };
    let allowed = allowed(name).await?;
    if allowed.as_ref().is_some_and(|allowed| allowed.cover(&requested)) || requested == Permissions::default() {
        return Ok(None);
    }

    // Only point out what's new when there's something to compare with...
    Ok(Some(PermissionRequest {
        request: serde_json::to_string(&requested)?,
        hosts: requested
            .hosts
            .into_iter()
            .map(|host| RequestedHost {
                is_new: allowed.as_ref().is_some_and(|allowed| !allowed.hosts.contains(&host)),
                host,
            })
            .collect(),
        secrets: requested
            .secrets
            .into_iter()
            .map(|(name, host)| RequestedSecret {
                is_new: allowed
                    .as_ref()
                    .is_some_and(|allowed| allowed.secrets.get(&name) != Some(&host)),
                name,
                host,
            })
            .collect(),
    }))
}

/// Allow what the named plugin asks for, unless that's no longer what `request` says.
pub async fn approve(name: &str, request: &str) -> laravel::Result<bool> {
    let Some(permissions) = requested(name).await? else {
        return Ok(false);
    };
    if serde_json::to_string(&permissions)? != request {
        return Ok(false);
    }

    PluginApproval::update_or_create(
        PluginApproval::plugin.eq(name),
        create!(PluginApproval { permissions, .. }),
    )
    .await?;

    Ok(true)
}

/// What the named plugin asks for, or `None` if it can't be read.
async fn requested(name: &str) -> laravel::Result<Option<Permissions>> {
    Ok(read(name)
        .await?
        .and_then(|(filename, source)| Permissions::requested(&filename, &source).ok()))
}

async fn allowed(name: &str) -> laravel::Result<Option<Permissions>> {
    let approval = PluginApproval::query()
        .filter(PluginApproval::plugin.eq(name))
        .first()
        .await?;

    Ok(approval.map(|approval| approval.permissions))
}

/// Run a plugin's source code and draw its screen as a PNG.
pub async fn draw(
    filename: String,
    source: String,
    access: Access,
    settings: Map<String, Value>,
) -> laravel::Result<Result<Vec<u8>, String>> {
    let timezone = laravel::config().section::<Display>().timezone.clone();
    let screen = json!({ "width": WIDTH, "height": HEIGHT, "timezone": timezone, "settings": settings }).to_string();

    // Changing a plugin, its settings or what it may do changes its key, so it never sees data that was stored before...
    let mut hasher = DefaultHasher::new();
    (&filename, &source, &screen, &access.hosts).hash(&mut hasher);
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
