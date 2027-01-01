use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jiff::{Timestamp, civil};
use rquickjs::convert::List;
use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Module, Promise, Runtime, Value};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::access::{Access, Transport};
use crate::compiler::Compiled;
use crate::layout;

/// How long a plugin's own code may run, not counting time spent waiting for responses.
const TIME_LIMIT: Duration = Duration::from_secs(1);
/// How long a plugin may wait for all of its responses.
const FETCH_LIMIT: Duration = Duration::from_secs(10);
const MEMORY_LIMIT: usize = 32 * 1024 * 1024;
/// How much of what a plugin writes to its console to keep.
const MAX_MESSAGES: usize = 100;
const MAX_MESSAGE: usize = 2_000;

/// What a plugin wrote to its console.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Message {
    /// The method it called, such as `warn`.
    pub level: String,
    pub text: String,
}

/// What a plugin's functions are called with.
pub struct Call<'a> {
    pub filename: &'a str,
    pub plugin: &'a Compiled,
    pub access: &'a Arc<Access>,
    pub transport: &'a Arc<dyn Transport>,
    pub now: Timestamp,
    pub timezone: &'a str,
    pub screen: &'a str,
    pub messages: &'a Rc<RefCell<Vec<Message>>>,
}

/// What a plugin's `data` function returned.
#[derive(Debug, Deserialize)]
pub struct Fetched {
    pub data: Json,
    /// How many seconds to keep it.
    pub refresh: f64,
    /// Whether it has a `data` function.
    pub has_data: bool,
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

pub struct Drawn {
    pub drawing: Drawing,
    /// How many pages there are.
    pub pages: u32,
    /// How wide a widget is, in pixels.
    pub width: u32,
}

/// What `__render` and `__widget` return.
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

impl Call<'_> {
    /// Run a plugin's `data` function, if it has one.
    pub fn fetch(&self, previous: &Json) -> Result<Fetched, String> {
        let json = call(self, "__data", &previous.to_string())?;

        serde_json::from_str(&json).map_err(|error| format!("{}: {error}", self.filename))
    }

    /// Draw one of a plugin's pages from its data, to fill a width and height. `updated` is what it's told about when that was
    /// fetched.
    pub fn render(
        &self,
        data: &Json,
        size: (u32, u32),
        page: u32,
        updated: Option<Timestamp>,
    ) -> Result<Drawn, String> {
        self.draw("__render", data, page, updated, |nodes, pages| {
            let (elements, pages) = layout::to_svg(&nodes, size, page, pages)?;

            Ok((elements, pages, size.0))
        })
    }

    /// Draw a plugin's widget from its data, to fill a height.
    pub fn widget(&self, data: &Json, size: (u32, u32), updated: Timestamp) -> Result<Drawn, String> {
        self.draw("__widget", data, 1, Some(updated), |nodes, _| {
            let (elements, width) = layout::widget_to_svg(nodes, size)?;

            Ok((elements, 1, width))
        })
    }

    fn draw(
        &self,
        function: &str,
        data: &Json,
        page: u32,
        updated: Option<Timestamp>,
        place: impl FnOnce(Vec<layout::Node>, u32) -> Result<(String, u32, u32), String>,
    ) -> Result<Drawn, String> {
        let input = json!({ "data": data, "page": page, "updated": updated });
        let json = call(self, function, &input.to_string())?;

        serde_json::from_str::<Rendered>(&json)
            .map_err(|error| error.to_string())
            .and_then(|rendered| match rendered {
                Rendered::Nodes { nodes, pages } => place(nodes, pages).map(|(elements, pages, width)| Drawn {
                    drawing: Drawing::Elements(elements),
                    pages,
                    width,
                }),
                Rendered::Skipped { skip } => Ok(Drawn {
                    drawing: Drawing::Skipped(skip),
                    pages: 0,
                    width: 0,
                }),
            })
            .map_err(|message| format!("{}: {message}", self.filename))
    }
}

/// Call one of the prelude's functions with a plugin's default export. This blocks.
fn call(
    Call {
        filename,
        plugin,
        access,
        transport,
        now,
        timezone,
        screen,
        messages,
    }: &Call,
    function: &str,
    data: &str,
) -> Result<String, String> {
    let started = Instant::now();
    let waited = Rc::new(Cell::new(Duration::ZERO));
    let is_over_time = {
        let waited = waited.clone();
        move || started.elapsed().saturating_sub(waited.get()) > TIME_LIMIT
    };

    let runtime = Runtime::new().map_err(|error| error.to_string())?;
    runtime.set_memory_limit(MEMORY_LIMIT);
    runtime.set_interrupt_handler(Some(Box::new(is_over_time.clone())));
    let context = Context::full(&runtime).map_err(|error| error.to_string())?;

    let image_wait = waited.clone();
    context.with(|ctx| {
        let run = || -> rquickjs::Result<String> {
            let globals = ctx.globals();
            let timezone = (*timezone).to_owned();
            let now = *now;
            globals.set(
                "date",
                Function::new(ctx.clone(), move |ctx: Ctx<'_>, value: String, pattern: String| {
                    date(&value, &pattern, now, &timezone).map_err(|message| Exception::throw_message(&ctx, &message))
                })?,
            )?;
            globals.set(
                "__fetch",
                Function::new(ctx.clone(), {
                    let (access, transport) = (Arc::clone(access), Arc::clone(transport));
                    move |ctx: Ctx<'_>, request: String| {
                        let started = Instant::now();
                        let response = serde_json::from_str(&request)
                            .map_err(|_| "`fetch` needs a URL, and text for each header and the body".to_owned())
                            .and_then(|request| {
                                let limit = FETCH_LIMIT.saturating_sub(waited.get());

                                access.fetch(&*transport, request, limit)
                            });
                        waited.set(waited.get() + started.elapsed());

                        response
                            .map(|(status, body)| List((status, body)))
                            .map_err(|message| Exception::throw_message(&ctx, &message))
                    }
                })?,
            )?;
            globals.set(
                "__fetchImage",
                Function::new(ctx.clone(), {
                    let (access, transport) = (Arc::clone(access), Arc::clone(transport));
                    let waited = image_wait;
                    move |ctx: Ctx<'_>, request: String| {
                        let started = Instant::now();
                        let image = serde_json::from_str(&request)
                            .map_err(|_| "`fetchImage` needs a URL, and text for each header and the body".to_owned())
                            .and_then(|request| {
                                let limit = FETCH_LIMIT.saturating_sub(waited.get());

                                access.fetch_image(&*transport, request, limit)
                            });
                        waited.set(waited.get() + started.elapsed());

                        image.map_err(|message| Exception::throw_message(&ctx, &message))
                    }
                })?,
            )?;
            globals.set(
                "secret",
                Function::new(ctx.clone(), {
                    let access = Arc::clone(access);
                    move |ctx: Ctx<'_>, name: String| {
                        access
                            .stand_in(&name)
                            .map_err(|message| Exception::throw_message(&ctx, &message))
                    }
                })?,
            )?;
            globals.set(
                "__log",
                Function::new(ctx.clone(), {
                    let messages = Rc::clone(messages);
                    move |level: String, text: String| {
                        let mut messages = messages.borrow_mut();
                        if messages.len() < MAX_MESSAGES {
                            messages.push(Message {
                                level,
                                text: text.chars().take(MAX_MESSAGE).collect(),
                            });
                        }
                    }
                })?,
            )?;
            ctx.eval::<(), _>(include_str!("prelude.js"))?;

            let (module, evaluated) = Module::declare(ctx.clone(), *filename, plugin.code.as_str())?.eval()?;
            evaluated.finish::<()>()?;

            let screen = ctx.json_parse(*screen)?;
            let exported: Value = module.namespace()?.get("default")?;

            globals
                .get::<_, Function>(function)?
                .call::<_, Promise>((exported, screen, data))?
                .finish()
        };

        run().catch(&ctx).map_err(|error| {
            if is_over_time() {
                return format!(
                    "{filename}: The plugin ran for more than {} second",
                    TIME_LIMIT.as_secs()
                );
            }

            describe(filename, plugin, &error)
        })
    })
}

/// Format the current time, a time such as `2026-12-26T09:30:00Z`, or a date such as `2026-12-26`.
fn date(value: &str, pattern: &str, now: Timestamp, timezone: &str) -> Result<String, String> {
    if let Ok(date) = value.parse::<civil::Date>()
        && value.len() == 10
    {
        return Ok(date.strftime(pattern).to_string());
    }

    let time = if value == "now" {
        now
    } else {
        value
            .parse::<Timestamp>()
            .map_err(|_| format!("`{value}` is not a date or time"))?
    };

    Ok(time
        .in_tz(timezone)
        .map_err(|error| error.to_string())?
        .strftime(pattern)
        .to_string())
}

fn describe(filename: &str, plugin: &Compiled, error: &CaughtError) -> String {
    let CaughtError::Exception(exception) = error else {
        return format!("{filename}: {error}");
    };
    let message = exception.message().unwrap_or_else(|| "Unknown error".to_owned());
    let position = exception.stack().and_then(|stack| {
        // Frames look like `at render (weather.jsx:4:20)`, innermost first...
        let (_, frame) = stack.split_once(&format!("{filename}:"))?;
        let mut numbers = frame.split(|c: char| !c.is_ascii_digit()).map(str::parse::<u32>);

        plugin.original_position(numbers.next()?.ok()?, numbers.next()?.ok()?)
    });

    match position {
        Some((line, column)) => format!("{filename}:{line}:{column}: {message}"),
        None => format!("{filename}: {message}"),
    }
}
