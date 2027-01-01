use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{CustomPlugin, Layout, PlaylistItem, PluginApproval, Slot};
use crate::plugins::{self, Drawing, Execution, MAX_CODE, Message};
use crate::screen::Canvas;
use crate::status_bar::{Readings, StatusBar};

/// What a new plugin starts with, unless it's a copy.
const EXAMPLE: &str = r#"export default definePlugin({
    settings: {
        name: { label: 'Name', default: 'world' },
    },

    render(_, { width, height, settings: { name } }) {
        return (
            <Column width={width} height={height} align="center" justify="center" gap={16}>
                <Text font="serif" size={96}>
                    Hello, {name}
                </Text>
                <Text size={24}>{date('now', '%A %-d %B')}</Text>
            </Column>
        );
    },
});
"#;
/// The most of a plugin's data to show, in characters.
const MAX_DATA: usize = 20_000;

#[laravel::query]
pub struct NewPlugin {
    /// The plugin to copy.
    from: Option<String>,
}

pub async fn create(Query(query): Query<NewPlugin>) -> laravel::Result<Page> {
    let names = plugins::names().await?;
    let from = query.from.filter(|from| names.contains(from));

    Ok(inertia::render(
        "CustomPlugins/Create",
        props! { from, plugins => names },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct StorePlugin {
    #[validate(required, max_length(40))]
    name: String,
    /// The plugin to copy, unless there's code from a file.
    from: Option<String>,
    code: Option<String>,
}

pub async fn store(Valid(form): Valid<StorePlugin>) -> laravel::Result<Redirect> {
    if !plugins::is_name(&form.name) || form.name.bytes().any(|byte| byte.is_ascii_uppercase()) {
        invalid!(name => "Use lowercase letters, numbers and dashes, such as my-plugin.");
    }
    if plugins::names().await?.contains(&form.name) {
        invalid!(name => "There's already a plugin with this name.");
    }

    let code = match (form.code, form.from) {
        (Some(code), _) => code,
        (None, Some(from)) => match plugins::read(&from).await? {
            Ok((_, code)) => code,
            Err(message) => invalid!(from => message),
        },
        (None, None) => EXAMPLE.to_owned(),
    };
    if code.len() > MAX_CODE {
        invalid!(code => "A plugin can be up to 256 KB.");
    }

    // It might share its name with one that was allowed before...
    forget_approval(&form.name).await?;
    let plugin = create!(CustomPlugin { name: form.name, code }).await?;

    Ok(Redirect::to(format!("/custom-plugins/{}/edit", plugin.name)))
}

#[laravel::query]
pub struct EditPlugin {
    /// The layout to draw the plugin in, where it fills the first part.
    layout: Option<Layout>,
    /// Whether to draw its widget instead, in a status bar.
    #[serde(default)]
    widget: bool,
}

/// What happened when the plugin ran just now, with its default settings.
#[derive(Serialize)]
struct Run {
    /// A data URL.
    image: Option<String>,
    problem: Option<String>,
    is_skip: bool,
    messages: Vec<Message>,
    /// What its `data` function returned, as JSON.
    data: Option<String>,
    refreshes_at: Option<Timestamp>,
    milliseconds: u128,
}

pub async fn edit(Params(name): Params<String>, Query(query): Query<EditPlugin>) -> laravel::Result<Page> {
    let plugin = find(&name).await?;
    let layout = query.layout.unwrap_or(Layout::Full);
    let has_widget = plugins::declares(&name, "widget").await?;
    let has_screen = !has_widget || plugins::declares(&name, "render").await?;
    let is_widget = has_widget && (query.widget || !has_screen);

    Ok(inertia::render(
        "CustomPlugins/Edit",
        props! {
            name => plugin.name,
            code => plugin.code,
            layout,
            has_widget,
            has_screen,
            is_widget,
            permission_request => plugins::permission_request(&name).await?,
            run => inertia::defer(async move || run(name, layout, is_widget).await),
        },
    ))
}

async fn run(name: String, layout: Layout, is_widget: bool) -> laravel::Result<Run> {
    let slot = Slot::new(name.clone());
    let canvas = Canvas::default();
    let part = &layout.place(canvas.size())[0];
    let (size, readings) = if is_widget {
        (StatusBar::widget_size(canvas.width), Some(&Readings::EXAMPLE))
    } else {
        ((part.width, part.height), None)
    };

    let Execution {
        drawing,
        refreshes_at,
        data,
        messages,
        took,
        ..
    } = plugins::inspect(&slot, size, readings).await?;
    let is_skip = matches!(drawing, Ok(Drawing::Skipped(_)));
    let (image, problem) = match drawing {
        Ok(Drawing::Elements(_)) if is_widget => {
            let bar = StatusBar {
                left: vec![StatusBar::widget(&name)],
                right: Vec::new(),
            };
            let drawn = bar.preview(&Readings::EXAMPLE, StatusBar::strip(canvas)).await?;

            (
                drawn.image,
                drawn.problems.into_iter().next().map(|(_, problem)| problem.message),
            )
        }
        Ok(Drawing::Elements(_)) => {
            let drawn = PlaylistItem::draw_slots(layout, &[slot], None, canvas, 1).await?;

            (drawn.image, None)
        }
        Ok(Drawing::Skipped(reason)) => (None, Some(reason)),
        Err(message) => (None, Some(message)),
    };

    Ok(Run {
        image: image.map(|image| format!("data:image/png;base64,{}", BASE64_STANDARD.encode(image))),
        problem,
        is_skip,
        messages,
        data: match data {
            Some(data) => Some(serde_json::to_string_pretty(&data)?.chars().take(MAX_DATA).collect()),
            None => None,
        },
        refreshes_at,
        milliseconds: took.as_millis(),
    })
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePlugin {
    #[validate(required)]
    code: String,
}

pub async fn update(Params(name): Params<String>, Valid(form): Valid<UpdatePlugin>) -> laravel::Result<Redirect> {
    let mut plugin = find(&name).await?;
    if form.code.len() > MAX_CODE {
        invalid!(code => "A plugin can be up to 256 KB.");
    }

    update!(plugin { code: form.code }).await?;

    Ok(Redirect::back())
}

pub async fn destroy(Params(name): Params<String>) -> laravel::Result<Redirect> {
    let plugin = find(&name).await?;

    db::transaction(async |_| {
        PlaylistItem::delete_with(&name).await?;
        forget_approval(&name).await?;
        plugin.delete().await
    })
    .await?;

    Ok(Redirect::to("/plugins"))
}

async fn find(name: &str) -> laravel::Result<CustomPlugin> {
    CustomPlugin::query()
        .filter(CustomPlugin::name.eq(name))
        .first()
        .await?
        .or_abort(404)
}

async fn forget_approval(name: &str) -> laravel::Result<()> {
    PluginApproval::query()
        .filter(PluginApproval::plugin.eq(name))
        .delete()
        .await?;

    Ok(())
}
