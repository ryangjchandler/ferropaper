mod access;
mod compiler;
mod engine;
mod github;
mod highlight;
mod images;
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
pub use images::to_data_url as image_to_data_url;
pub use permissions::Permissions;
pub use review::Review;
pub use settings::{SettingSummary, Settings};

use crate::config::display::Display;
use crate::models::{InstalledPlugin, PluginApproval, Slot, Webhook};

/// How long to wait before asking for data again after a plugin fails to get it.
const RETRY_SECONDS: i64 = 60;
/// How long a plugin can compare its data with what it returned before.
const PREVIOUS_DAYS: i64 = 90;
/// The most data to keep for that, in bytes of JSON.
const MAX_PREVIOUS: usize = 256 * 1024;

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

#[derive(Deserialize)]
struct Size {
    width: u32,
    height: u32,
}

/// What other software can send to a plugin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebhookKind {
    Data,
    Image,
}

impl WebhookKind {
    /// Read a plugin's `webhook` export, without running it.
    fn declared(filename: &str, source: &str) -> Result<Option<Self>, String> {
        compiler::exported_value(filename, source, "webhook")?
            .map(serde_json::from_value)
            .transpose()
            .map_err(|_| format!("{filename}: `webhook` must be \"data\" or \"image\""))
    }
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
    addresses: Vec<RequestedAddress>,
    secrets: Vec<RequestedSecret>,
}

#[derive(Serialize)]
struct RequestedHost {
    host: String,
    /// Whether this wasn't part of what the plugin was allowed before.
    is_new: bool,
}

#[derive(Serialize)]
struct RequestedAddress {
    /// The setting that holds it.
    setting: String,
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
            addresses: requested
                .addresses
                .into_iter()
                .map(|setting| RequestedAddress {
                    is_new: allowed.is_some_and(|allowed| !allowed.addresses.contains(&setting)),
                    setting,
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
    match prepare(slot, size).await? {
        Ok(run) => run.draw().await,
        Err(message) => Ok(Err(message)),
    }
}

/// Fetch a slot's data again the next time it's drawn.
pub async fn forget(slot: &Slot, size: (u32, u32)) -> laravel::Result<()> {
    if let Ok(run) = prepare(slot, size).await? {
        cache::forget(&run.data_key).await?;
    }

    Ok(())
}

async fn prepare(slot: &Slot, size: (u32, u32)) -> laravel::Result<Result<Run, String>> {
    let Slot {
        plugin: name,
        choices,
        key,
    } = slot;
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
    let webhook = match (WebhookKind::declared(&filename, &source), key) {
        (Ok(Some(_)), Some(key)) => Webhook::last_sent(key).await?,
        (Ok(_), _) => None,
        (Err(message), _) => return Ok(Err(message)),
    };

    Ok(Ok(Run::new(
        filename,
        source,
        Access::new(requested, &settings),
        settings,
        webhook.unwrap_or_default(),
        size,
    )))
}

/// What the named plugin accepts through a webhook, if anything.
pub async fn webhook_kind(name: &str) -> laravel::Result<Option<WebhookKind>> {
    Ok(read(name)
        .await?
        .ok()
        .and_then(|(filename, source)| WebhookKind::declared(&filename, &source).ok().flatten()))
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
    size: (u32, u32),
) -> laravel::Result<Result<(Drawing, Option<Timestamp>), String>> {
    Run::new(filename, source, access, settings, Value::Null, size)
        .draw()
        .await
}

/// A plugin with everything it needs to run.
struct Run {
    filename: String,
    source: String,
    access: Access,
    timezone: String,
    /// What the plugin is told about the screen, as JSON.
    screen: String,
    /// Whether what it was sent asks for it to be skipped, as TRMNL's private plugins can.
    is_skipped: bool,
    /// Where its data is kept until it's due to be fetched again.
    data_key: String,
    /// Where its last data is kept for longer, to compare new data with.
    previous_key: String,
}

impl Run {
    fn new(
        filename: String,
        source: String,
        access: Access,
        settings: Map<String, Value>,
        webhook: Value,
        (width, height): (u32, u32),
    ) -> Self {
        let timezone = laravel::config().section::<Display>().timezone.clone();
        let mut screen = json!({ "width": width, "height": height, "timezone": timezone, "settings": settings });

        // Changing a plugin, its settings or what it may do changes its keys, so it never sees data from before...
        let mut hasher = DefaultHasher::new();
        (&filename, &source, screen.to_string(), &access.hosts).hash(&mut hasher);
        for Secret { name, host, value } in &access.secrets {
            (name, host, value.is_some()).hash(&mut hasher);
        }
        let previous_key = format!("plugin-previous:{:016x}", hasher.finish());

        // ...and it gets to look at what it's sent straight away.
        webhook.to_string().hash(&mut hasher);
        let data_key = format!("plugin-data:{:016x}", hasher.finish());
        let is_skipped = webhook["TRMNL_SKIP_DISPLAY"] == true;
        screen["webhook"] = webhook;

        Self {
            filename,
            source,
            access,
            timezone,
            screen: screen.to_string(),
            is_skipped,
            data_key,
            previous_key,
        }
    }

    async fn draw(self) -> laravel::Result<Result<(Drawing, Option<Timestamp>), String>> {
        if self.is_skipped {
            return Ok(Ok((
                Drawing::Skipped("The data it was sent says to skip it".to_owned()),
                None,
            )));
        }

        let Self {
            filename,
            source,
            access,
            timezone,
            screen,
            data_key,
            previous_key,
            ..
        } = self;
        let size: Size = serde_json::from_str(&screen)?;
        let cached: Option<Stored> = cache::get(&data_key).await?;
        let previous: Value = match &cached {
            Some(_) => Value::Null,
            None => cache::get(&previous_key).await?.unwrap_or_default(),
        };

        let access = Arc::new(access);
        let now = laravel::now().timestamp();
        let drawn = task::spawn_blocking(move || {
            let plugin = match compiler::compile(&filename, &source) {
                Ok(plugin) => plugin,
                Err(message) => return (Err(message), None),
            };
            let call =
                |function, data: &str| engine::call(&filename, &plugin, &access, function, &timezone, &screen, data);

            let (stored, lifetime) = match cached {
                Some(stored) => (stored, None),
                None => {
                    let fetched = call("__data", &previous.to_string()).and_then(|json| {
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
                        Rendered::Nodes(nodes) => {
                            layout::to_svg(&nodes, size.width, size.height).map(Drawing::Elements)
                        }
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
            if let (Ok(data), Some(_)) = (&stored.data, stored.refreshes_at)
                && data["__skip"].is_null()
                && data.to_string().len() <= MAX_PREVIOUS
            {
                cache::put(&previous_key, data, PREVIOUS_DAYS.days()).await?;
            }
            cache::put(&data_key, stored, lifetime.seconds()).await?;
        }

        Ok(drawing)
    }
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
