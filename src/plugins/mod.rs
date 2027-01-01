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

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::{cache, task};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub use access::{Access, Secret};
pub use engine::Message;
pub use github::{Latest, MAX_CODE, sha256};
pub use images::to_data_url as image_to_data_url;
pub use permissions::Permissions;
pub use review::Review;
pub use settings::{SettingSummary, Settings};

use crate::config::display::Display;
use crate::models::{CustomPlugin, InstalledPlugin, PluginApproval, Slot, Webhook};
use crate::status_bar::Readings;

/// How long to wait before asking for data again after a plugin fails to get it. This doubles each time it fails.
const RETRY_SECONDS: i64 = 60;
const MAX_RETRY_SECONDS: i64 = 60 * 60;
/// How long to remember that a plugin keeps failing.
const FAILURE_DAYS: i64 = 1;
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
    /// When this was fetched, for plugins that fetch some.
    #[serde(default)]
    fetched_at: Option<Timestamp>,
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
    /// Read a plugin's `webhook`, without running it.
    fn declared(filename: &str, source: &str) -> Result<Option<Self>, String> {
        compiler::declared_value(filename, source, "webhook")?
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
    Nodes {
        nodes: Vec<layout::Node>,
        /// How many pages the plugin says it has.
        pages: u32,
    },
    Skipped {
        skip: String,
    },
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

/// Everything that happened when a plugin ran.
pub struct Execution {
    /// The error is the plugin's fault, and is written for whoever is editing it.
    pub drawing: Result<Drawing, String>,
    /// Whether it goes up to the page that was asked for. Otherwise it drew its last.
    pub has_page: bool,
    /// How wide a widget is, in pixels.
    pub width: u32,
    /// When its data was fetched, if it fetches some.
    pub fetched_at: Option<Timestamp>,
    /// When the plugin next fetches data, if it does.
    pub refreshes_at: Option<Timestamp>,
    /// What its `data` function returned, if it has one.
    pub data: Option<Value>,
    pub messages: Vec<Message>,
    pub took: Duration,
}

impl Execution {
    /// What there is to say about a plugin that didn't run.
    fn without_running(drawing: Result<Drawing, String>) -> Self {
        Self {
            drawing,
            has_page: false,
            width: 0,
            fetched_at: None,
            refreshes_at: None,
            data: None,
            messages: Vec::new(),
            took: Duration::ZERO,
        }
    }
}

/// Run a plugin with what was chosen for its settings, to fill a width and height with one of its pages. It isn't told
/// when its data was fetched if the status bar says that already.
pub async fn render(slot: &Slot, size: (u32, u32), page: u32, bar_says_updated: bool) -> laravel::Result<Execution> {
    match prepare(slot, size, None).await? {
        Ok(run) => {
            Run {
                page,
                bar_says_updated,
                ..run
            }
            .execute()
            .await
        }
        Err(message) => Ok(Execution::without_running(Err(message))),
    }
}

/// Run a plugin's widget with what was chosen for its settings, to fill the height of a status bar. With the drawing comes how wide
/// it is.
pub async fn render_widget(
    slot: &Slot,
    size: (u32, u32),
    readings: &Readings,
) -> laravel::Result<Result<(Drawing, u32), String>> {
    let run = match prepare(slot, size, Some(readings)).await? {
        Ok(run) => run,
        Err(message) => return Ok(Err(message)),
    };
    let Execution { drawing, width, .. } = run.execute().await?;

    Ok(drawing.map(|drawing| (drawing, width)))
}

/// Run a plugin with fresh data, for whoever is writing it. With readings, this runs its widget.
pub async fn inspect(slot: &Slot, size: (u32, u32), readings: Option<&Readings>) -> laravel::Result<Execution> {
    let run = match prepare(slot, size, readings).await? {
        Ok(run) => run,
        Err(message) => {
            return Ok(Execution::without_running(Err(message)));
        }
    };
    run.forget().await?;

    run.execute().await
}

/// Fetch a slot's data again the next time it's drawn.
pub async fn forget(slot: &Slot, size: (u32, u32)) -> laravel::Result<()> {
    match prepare(slot, size, None).await? {
        Ok(run) => run.forget().await,
        Err(_) => Ok(()),
    }
}

async fn prepare(slot: &Slot, size: (u32, u32), readings: Option<&Readings>) -> laravel::Result<Result<Run, String>> {
    let Slot {
        plugin: name,
        choices,
        refresh,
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
        return Ok(Err(format!("{filename}: Allow this plugin's permissions first")));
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

    let run = Run::new(
        filename,
        source,
        Access::new(requested, &settings),
        settings,
        webhook.unwrap_or_default(),
        *refresh,
        size,
    );

    Ok(Ok(match readings {
        Some(readings) => run.for_widget(readings),
        None => run,
    }))
}

/// Code that someone is writing, which doesn't have to be one of this server's plugins.
pub struct Draft<'a> {
    pub filename: &'a str,
    pub source: &'a str,
    /// Settings by name, with values as text. The rest have their defaults.
    pub choices: &'a [(String, String)],
    /// What its webhook was sent: JSON, or an image.
    pub webhook: Option<&'a [u8]>,
}

impl Draft<'_> {
    /// Run it with fresh data and everything it asks for, so this is only for whoever could run the code themselves.
    pub async fn run(&self, size: (u32, u32), page: u32, readings: Option<&Readings>) -> laravel::Result<Execution> {
        let run = match self.prepare(size) {
            Ok(run) => Run { page, ..run },
            Err(message) => return Ok(Execution::without_running(Err(message))),
        };
        let run = match readings {
            Some(readings) => run.for_widget(readings),
            None => run,
        };
        run.forget().await?;

        run.execute().await
    }

    fn prepare(&self, size: (u32, u32)) -> Result<Run, String> {
        let (filename, source) = (self.filename, self.source);
        let permissions = Permissions::requested(filename, source)?;
        let settings = Settings::declared(filename, source)?;
        let choices = self
            .choices
            .iter()
            .map(|(name, text)| Ok((name.clone(), settings.read(name, text)?)))
            .collect::<Result<Map<_, _>, String>>()?;
        let settings = settings.values(&choices.into());
        let webhook = match (WebhookKind::declared(filename, source)?, self.webhook) {
            (Some(WebhookKind::Data), Some(sent)) => {
                serde_json::from_slice(sent).map_err(|error| format!("The webhook's data isn't JSON: {error}"))?
            }
            (Some(WebhookKind::Image), Some(sent)) => image_to_data_url(sent)?.into(),
            (None, Some(_)) => return Err(format!("{filename}: This plugin has no `webhook`")),
            (_, None) => Value::Null,
        };

        Ok(Run::new(
            filename.to_owned(),
            source.to_owned(),
            Access::new(permissions, &settings),
            settings,
            webhook,
            None,
            size,
        ))
    }
}

/// Whether the named plugin fetches data, which is worth choosing a time for.
pub async fn fetches(name: &str) -> laravel::Result<bool> {
    declares(name, "data").await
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
    Run::new(filename, source, access, settings, Value::Null, None, size)
        .draw()
        .await
}

/// A plugin with everything it needs to run.
struct Run {
    filename: String,
    source: String,
    access: Access,
    timezone: String,
    /// What the plugin is told about the screen.
    screen: Value,
    /// Whether to run its widget, instead of drawing a screen.
    is_widget: bool,
    /// When what's on the screen was updated, for a widget. Anything else goes by its own data.
    updated: Option<Timestamp>,
    /// Whether the status bar says when the data was fetched, so that the plugin doesn't.
    bar_says_updated: bool,
    /// Which page to draw, counting from 1.
    page: u32,
    /// Whether what it was sent asks for it to be skipped, as TRMNL's private plugins can.
    is_skipped: bool,
    /// How many seconds to keep its data, instead of what it says.
    refresh: Option<i32>,
    /// Where its data is kept until it's due to be fetched again.
    data_key: String,
    /// Where its last data is kept for longer, to compare new data with.
    previous_key: String,
    /// Where the number of times in a row that it failed to get data is kept.
    failures_key: String,
}

impl Run {
    fn new(
        filename: String,
        source: String,
        access: Access,
        settings: Map<String, Value>,
        webhook: Value,
        refresh: Option<i32>,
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
        (webhook.to_string(), refresh).hash(&mut hasher);
        let data_key = format!("plugin-data:{:016x}", hasher.finish());
        let is_skipped = webhook["TRMNL_SKIP_DISPLAY"] == true;
        screen["webhook"] = webhook;

        Self {
            filename,
            source,
            access,
            timezone,
            screen,
            is_widget: false,
            updated: None,
            bar_says_updated: false,
            page: 1,
            is_skipped,
            refresh,
            failures_key: format!("{data_key}:failures"),
            data_key,
            previous_key,
        }
    }

    /// Run its widget, and tell it about the device.
    fn for_widget(mut self, readings: &Readings) -> Self {
        self.is_widget = true;
        self.updated = readings.updated;
        self.screen["device"] = json!(readings);

        self
    }

    /// Fetch its data again next time, even if it keeps failing.
    async fn forget(&self) -> laravel::Result<()> {
        cache::forget(&self.data_key).await?;
        cache::forget(&self.failures_key).await?;

        Ok(())
    }

    async fn draw(self) -> laravel::Result<Result<(Drawing, Option<Timestamp>), String>> {
        let Execution {
            drawing, refreshes_at, ..
        } = self.execute().await?;

        Ok(drawing.map(|drawing| (drawing, refreshes_at)))
    }

    async fn execute(self) -> laravel::Result<Execution> {
        if self.is_skipped {
            return Ok(Execution::without_running(Ok(Drawing::Skipped(
                "The data it was sent says to skip it".to_owned(),
            ))));
        }

        let Self {
            filename,
            source,
            access,
            timezone,
            screen,
            is_widget,
            updated,
            bar_says_updated,
            page,
            data_key,
            previous_key,
            failures_key,
            refresh,
            ..
        } = self;
        let screen = screen.to_string();
        let size: Size = serde_json::from_str(&screen)?;
        let cached: Option<Stored> = cache::get(&data_key).await?;
        let previous: Value = match &cached {
            Some(_) => Value::Null,
            None => cache::get(&previous_key).await?.unwrap_or_default(),
        };

        let failures: i64 = match &cached {
            Some(_) => 0,
            None => cache::get(&failures_key).await?.unwrap_or_default(),
        };

        let started = Instant::now();
        let access = Arc::new(access);
        let now = laravel::now().timestamp();
        let (drawing, messages, stored, lifetime) = task::spawn_blocking(move || {
            let messages = Rc::new(RefCell::new(Vec::new()));
            let plugin = match compiler::compile(&filename, &source) {
                Ok(plugin) => plugin,
                Err(message) => return (Err(message), Vec::new(), None, None),
            };
            let call = |function, data: &str| {
                engine::call(
                    &engine::Call {
                        filename: &filename,
                        plugin: &plugin,
                        access: &access,
                        timezone: &timezone,
                        screen: &screen,
                        messages: &messages,
                    },
                    function,
                    data,
                )
            };

            let (stored, lifetime) = match cached {
                Some(stored) => (stored, None),
                None => {
                    let fetched = call("__data", &previous.to_string()).and_then(|json| {
                        serde_json::from_str::<Fetched>(&json).map_err(|error| format!("{filename}: {error}"))
                    });
                    let lifetime = fetched.as_ref().map_or(retry_seconds(failures), |fetched| {
                        refresh.map_or(fetched.refresh.ceil() as i64, i64::from)
                    });
                    let has_data = fetched.as_ref().is_ok_and(|fetched| fetched.has_data);

                    (
                        Stored {
                            data: fetched.map(|fetched| fetched.data),
                            fetched_at: has_data.then_some(now),
                            refreshes_at: has_data.then(|| now.checked_add(lifetime.seconds()).ok()).flatten(),
                        },
                        Some(lifetime),
                    )
                }
            };

            let drawing = stored.data.clone().and_then(|data| {
                let updated = if is_widget {
                    Some(updated.unwrap_or(now))
                } else {
                    stored.fetched_at.filter(|_| !bar_says_updated)
                };
                let function = if is_widget { "__widget" } else { "__render" };
                let json = call(
                    function,
                    &json!({ "data": data, "page": page, "updated": updated }).to_string(),
                )?;

                serde_json::from_str::<Rendered>(&json)
                    .map_err(|error| error.to_string())
                    .and_then(|rendered| match rendered {
                        Rendered::Nodes { nodes, .. } if is_widget => {
                            let (elements, width) = layout::widget_to_svg(nodes, (size.width, size.height))?;

                            Ok((Drawing::Elements(elements), false, width))
                        }
                        Rendered::Nodes { nodes, pages } => {
                            let (elements, pages) = layout::to_svg(&nodes, (size.width, size.height), page, pages)?;

                            Ok((Drawing::Elements(elements), page <= pages, size.width))
                        }
                        Rendered::Skipped { skip } => Ok((Drawing::Skipped(skip), false, 0)),
                    })
                    .map_err(|message| format!("{filename}: {message}"))
            });

            (drawing, messages.take(), Some(stored), lifetime)
        })
        .await?;
        let took = started.elapsed();
        let (has_page, width) = drawing
            .as_ref()
            .map_or((false, 0), |(_, has_page, width)| (*has_page, *width));

        if let (Some(stored), Some(lifetime)) = (&stored, lifetime) {
            if let (Ok(data), Some(_)) = (&stored.data, stored.refreshes_at)
                && data["__skip"].is_null()
                && data.to_string().len() <= MAX_PREVIOUS
            {
                cache::put(&previous_key, data, PREVIOUS_DAYS.days()).await?;
            }
            cache::put(&data_key, stored, lifetime.seconds()).await?;

            if stored.data.is_err() {
                cache::put(&failures_key, failures + 1, FAILURE_DAYS.days()).await?;
            } else if failures > 0 {
                cache::forget(&failures_key).await?;
            }
        }

        Ok(Execution {
            drawing: drawing.map(|(drawing, ..)| drawing),
            has_page,
            width,
            fetched_at: stored.as_ref().and_then(|stored| stored.fetched_at),
            refreshes_at: stored.as_ref().and_then(|stored| stored.refreshes_at),
            data: stored
                .filter(|stored| stored.refreshes_at.is_some())
                .and_then(|stored| stored.data.ok()),
            messages,
            took,
        })
    }
}

/// How long to wait after a plugin fails, when it has already failed this many times in a row.
fn retry_seconds(failures: i64) -> i64 {
    (RETRY_SECONDS << failures.clamp(0, 10)).min(MAX_RETRY_SECONDS)
}

/// A plugin as the screen builder offers it.
#[derive(Serialize)]
pub struct CatalogueEntry {
    name: String,
    /// Whether it fills a screen, or part of one.
    is_screen: bool,
    /// Whether it has a widget for the status bar.
    is_widget: bool,
    /// Each setting with its default.
    settings: Vec<SettingSummary>,
    fetches: bool,
    webhook: Option<WebhookKind>,
    permission_request: Option<PermissionRequest>,
}

/// Every plugin, with what someone can choose for it.
pub async fn catalogue() -> laravel::Result<Vec<CatalogueEntry>> {
    let (screens, widgets) = by_use().await?;
    let mut entries = Vec::new();

    for name in names().await? {
        entries.push(CatalogueEntry {
            is_screen: screens.contains(&name),
            is_widget: widgets.contains(&name),
            settings: settings(&name).await?.unwrap_or_default().summarize(),
            fetches: fetches(&name).await?,
            webhook: webhook_kind(&name).await?,
            permission_request: permission_request(&name).await?,
            name,
        });
    }

    Ok(entries)
}

/// The names of every plugin there is, in alphabetical order.
pub async fn names() -> laravel::Result<BTreeSet<String>> {
    let mut names = included().await?;
    names.extend(InstalledPlugin::query().pluck(InstalledPlugin::name).await?);
    names.extend(CustomPlugin::query().pluck(CustomPlugin::name).await?);

    Ok(names)
}

/// The names of the plugins that fill a screen, and of those with a widget for the status bar. Some do both.
pub async fn by_use() -> laravel::Result<(BTreeSet<String>, BTreeSet<String>)> {
    let mut screens = names().await?;
    let mut widgets = BTreeSet::new();

    for name in &screens {
        if declares(name, "widget").await? {
            widgets.insert(name.clone());
        }
    }
    for name in &widgets {
        if !declares(name, "render").await? {
            screens.remove(name);
        }
    }

    Ok((screens, widgets))
}

/// Whether the named plugin has something, such as `widget`.
pub async fn declares(name: &str, property: &str) -> laravel::Result<bool> {
    Ok(read(name).await?.is_ok_and(|(filename, source)| {
        // Parsing takes longer than looking for the word...
        source.contains(property) && compiler::declares(&filename, &source, property)
    }))
}

/// The names of the plugins in `plugins/`, in alphabetical order.
pub async fn included() -> laravel::Result<BTreeSet<String>> {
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

/// A plugin's name in words, such as `Hacker news`.
pub fn describe(name: &str) -> String {
    if is_installed(name) {
        return name.to_owned();
    }
    let words: Vec<&str> = name
        .split('-')
        .map(|word| match word {
            "github" => "GitHub",
            "rss" => "RSS",
            "wifi" => "Wi-Fi",
            "todo" => "to-do",
            word => word,
        })
        .collect();
    let words = words.join(" ");
    let first = words.chars().next().map(char::to_uppercase).into_iter().flatten();

    first.chain(words.chars().skip(1)).collect()
}

pub fn is_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Installed plugins are named after their repository, such as `someone/trains`, and the folder they're in if any.
fn is_installed(name: &str) -> bool {
    name.contains('/')
}

/// The named plugin's filename and source code, or why there's nothing to run.
pub async fn read(name: &str) -> laravel::Result<Result<(String, String), String>> {
    if is_installed(name) {
        return read_installed(name).await;
    }

    if is_name(name) {
        let written = CustomPlugin::query()
            .filter(CustomPlugin::name.eq(name))
            .first()
            .await?;
        if let Some(plugin) = written {
            return Ok(Ok((format!("{name}.tsx"), plugin.code)));
        }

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

    Ok(Err(format!("There is no plugin named {name}")))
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
