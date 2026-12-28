mod access;
mod compiler;
mod engine;
mod github;
mod highlight;
mod layout;
mod network;
mod permissions;
mod review;
mod settings;

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::{cache, task};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub use access::{Access, Secret};
pub use github::{Latest, sha256};
pub use permissions::Permissions;
pub use review::Review;
pub use settings::{SettingSummary, Settings};

use crate::config::display::Display;
use crate::models::{InstalledPlugin, PluginApproval, Slot};

/// How long to wait before asking for data again after a plugin fails to get it.
const RETRY_SECONDS: i64 = 60;

#[derive(Debug, Deserialize)]
struct Fetched {
    data: Value,
    refresh: f64,
    has_data: bool,
}

/// What a plugin's `data` function returned, kept until it runs again.
#[derive(Clone, Serialize, Deserialize)]
struct Stored {
    data: Result<Value, String>,
    /// When there will be new data, for plugins that fetch some.
    refreshes_at: Option<Timestamp>,
}

/// What a plugin decided to show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Drawing {
    /// SVG elements that fill the space it was given.
    Elements(String),
    /// Why it has nothing to show for now.
    Skipped(String),
}

/// What `__render` returns.
#[derive(Deserialize)]
#[serde(untagged)]
enum Rendered {
    Nodes(Vec<layout::Node>),
    Skipped { skip: String },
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

impl PermissionRequest {
    /// Point out what's new, when there's something to compare with.
    fn new(requested: Permissions, allowed: Option<&Permissions>) -> Self {
        Self {
            request: serde_json::to_string(&requested).expect("permissions are always valid JSON"),
            hosts: requested
                .hosts
                .into_iter()
                .map(|host| RequestedHost {
                    is_new: allowed.is_some_and(|allowed| !allowed.hosts.contains(&host)),
                    host,
                })
                .collect(),
            secrets: requested
                .secrets
                .into_iter()
                .map(|(name, host)| RequestedSecret {
                    is_new: allowed.is_some_and(|allowed| allowed.secrets.get(&name) != Some(&host)),
                    name,
                    host,
                })
                .collect(),
        }
    }
}

/// Run a plugin with what was chosen for its settings, to fill a width and height. With the drawing comes when the
/// plugin next fetches data, if it does.
///
/// The inner error is the plugin's fault, and is written for whoever is editing it.
pub async fn render(slot: &Slot, size: (u32, u32)) -> laravel::Result<Result<(Drawing, Option<Timestamp>), String>> {
    let Slot { plugin: name, choices } = slot;
    let (filename, source) = match read(name).await? {
        Ok(plugin) => plugin,
        Err(message) => return Ok(Err(message)),
    };
    let requested = match Permissions::requested(&filename, &source) {
        Ok(requested) => requested,
        Err(message) => return Ok(Err(message)),
    };
    if !is_installed(name) && !allowed(name).await?.unwrap_or_default().cover(&requested) {
        return Ok(Err(format!(
            "{filename}: Allow this plugin's permissions in the playlist"
        )));
    }
    let settings = match Settings::declared(&filename, &source) {
        Ok(settings) => settings.values(choices),
        Err(message) => return Ok(Err(message)),
    };

    draw(filename, source, Access::new(requested), settings, size).await
}

/// The named plugin's settings, or `None` if they can't be read.
pub async fn settings(name: &str) -> laravel::Result<Option<Settings>> {
    Ok(read(name)
        .await?
        .ok()
        .and_then(|(filename, source)| Settings::declared(&filename, &source).ok()))
}

/// What the named plugin needs permission for before it can run, if anything.
pub async fn permission_request(name: &str) -> laravel::Result<Option<PermissionRequest>> {
    // Installing a plugin allows exactly the code that was reviewed, and what it asks for with it...
    if is_installed(name) {
        return Ok(None);
    }
    let Some(requested) = requested(name).await? else {
        return Ok(None);
    };
    let allowed = allowed(name).await?;
    if allowed.as_ref().is_some_and(|allowed| allowed.cover(&requested)) || requested == Permissions::default() {
        return Ok(None);
    }

    Ok(Some(PermissionRequest::new(requested, allowed.as_ref())))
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
        .ok()
        .and_then(|(filename, source)| Permissions::requested(&filename, &source).ok()))
}

async fn allowed(name: &str) -> laravel::Result<Option<Permissions>> {
    let approval = PluginApproval::query()
        .filter(PluginApproval::plugin.eq(name))
        .first()
        .await?;

    Ok(approval.map(|approval| approval.permissions))
}

/// Run a plugin's source code to fill a width and height.
pub async fn draw(
    filename: String,
    source: String,
    access: Access,
    settings: Map<String, Value>,
    (width, height): (u32, u32),
) -> laravel::Result<Result<(Drawing, Option<Timestamp>), String>> {
    let timezone = laravel::config().section::<Display>().timezone.clone();
    let screen = json!({ "width": width, "height": height, "timezone": timezone, "settings": settings }).to_string();

    // Changing a plugin, its settings or what it may do changes its key, so it never sees data that was stored before...
    let mut hasher = DefaultHasher::new();
    (&filename, &source, &screen, &access.hosts).hash(&mut hasher);
    for Secret { name, host, value } in &access.secrets {
        (name, host, value.is_some()).hash(&mut hasher);
    }
    let key = format!("plugin-data:{:016x}", hasher.finish());

    let cached: Option<Stored> = cache::get(&key).await?;

    let access = Arc::new(access);
    let now = laravel::now().timestamp();
    let drawn = task::spawn_blocking(move || {
        let plugin = match compiler::compile(&filename, &source) {
            Ok(plugin) => plugin,
            Err(message) => return (Err(message), None),
        };
        let call = |function, data: &str| engine::call(&filename, &plugin, &access, function, &timezone, &screen, data);

        let (stored, lifetime) = match cached {
            Some(stored) => (stored, None),
            None => {
                let fetched = call("__data", "null").and_then(|json| {
                    serde_json::from_str::<Fetched>(&json).map_err(|error| format!("{filename}: {error}"))
                });
                let lifetime = fetched
                    .as_ref()
                    .map_or(RETRY_SECONDS, |fetched| fetched.refresh.ceil() as i64);
                let has_data = fetched.as_ref().is_ok_and(|fetched| fetched.has_data);

                (
                    Stored {
                        data: fetched.map(|fetched| fetched.data),
                        refreshes_at: has_data.then(|| now.checked_add(lifetime.seconds()).ok()).flatten(),
                    },
                    Some(lifetime),
                )
            }
        };

        let drawing = stored.data.clone().and_then(|data| {
            let json = call("__render", &data.to_string())?;

            serde_json::from_str::<Rendered>(&json)
                .map_err(|error| error.to_string())
                .and_then(|rendered| match rendered {
                    Rendered::Nodes(nodes) => layout::to_svg(&nodes, width, height).map(Drawing::Elements),
                    Rendered::Skipped { skip } => Ok(Drawing::Skipped(skip)),
                })
                .map_err(|message| format!("{filename}: {message}"))
        });

        let drawing = drawing.map(|drawing| (drawing, stored.refreshes_at));

        (drawing, lifetime.map(|lifetime| (stored, lifetime)))
    })
    .await?;

    let (drawing, fresh) = drawn;
    if let Some((stored, lifetime)) = fresh {
        cache::put(&key, stored, lifetime.seconds()).await?;
    }

    Ok(drawing)
}

/// The names of every plugin in `plugins/` and every installed one, in alphabetical order.
pub async fn names() -> laravel::Result<BTreeSet<String>> {
    let mut names: BTreeSet<String> = InstalledPlugin::query()
        .pluck(InstalledPlugin::name)
        .await?
        .into_iter()
        .collect();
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

/// A plugin's name in words, such as `Hacker news`.
pub fn describe(name: &str) -> String {
    if is_installed(name) {
        return name.to_owned();
    }
    let words = name.replace('-', " ");
    let first = words.chars().next().map(char::to_uppercase).into_iter().flatten();

    first.chain(words.chars().skip(1)).collect()
}

fn is_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Installed plugins are named after their repository, such as `someone/trains`, and the folder they're in if any.
fn is_installed(name: &str) -> bool {
    name.contains('/')
}

/// The named plugin's filename and source code, or why there's nothing to run.
async fn read(name: &str) -> laravel::Result<Result<(String, String), String>> {
    if is_installed(name) {
        return read_installed(name).await;
    }

    if is_name(name) {
        for extension in ["jsx", "tsx"] {
            let filename = format!("{name}.{extension}");
            let path = laravel::config().app.base_path.join("plugins").join(&filename);

            match tokio::fs::read_to_string(path).await {
                Ok(source) => return Ok(Ok((filename, source))),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
    }

    Ok(Err(format!("There is no plugins/{name}.jsx or plugins/{name}.tsx")))
}

async fn read_installed(name: &str) -> laravel::Result<Result<(String, String), String>> {
    let plugin = InstalledPlugin::query()
        .filter(InstalledPlugin::name.eq(name))
        .first()
        .await?;

    Ok(match plugin {
        Some(plugin) if sha256(&plugin.code) == plugin.sha256 => Ok((plugin.filename, plugin.code)),
        Some(_) => Err(format!(
            "The code of {name} has changed since it was installed. Remove it, then install it again"
        )),
        None => Err(format!("{name} isn't installed")),
    })
}
