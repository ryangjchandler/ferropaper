use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use laravel::time::{Timestamp, civil};
use rquickjs::convert::List;
use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Module, Promise, Runtime, Value};
use serde::Serialize;
use tokio::runtime::Handle;

use super::access::Access;
use super::compiler::Compiled;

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
    pub timezone: &'a str,
    pub screen: &'a str,
    pub messages: &'a Rc<RefCell<Vec<Message>>>,
}

/// Call one of the prelude's functions with a plugin's default export. This blocks, and needs a Tokio runtime for `fetch`.
pub fn call(
    Call {
        filename,
        plugin,
        access,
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
            globals.set(
                "date",
                Function::new(ctx.clone(), move |ctx: Ctx<'_>, value: String, pattern: String| {
                    date(&value, &pattern, &timezone).map_err(|message| Exception::throw_message(&ctx, &message))
                })?,
            )?;
            globals.set(
                "__fetch",
                Function::new(ctx.clone(), {
                    let access = Arc::clone(access);
                    move |ctx: Ctx<'_>, request: String| {
                        let started = Instant::now();
                        let response = serde_json::from_str(&request)
                            .map_err(|_| "`fetch` needs a URL, and text for each header and the body".to_owned())
                            .and_then(|request| {
                                let limit = FETCH_LIMIT.saturating_sub(waited.get());

                                Handle::current().block_on(access.fetch(request, limit))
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
                    let access = Arc::clone(access);
                    let waited = image_wait;
                    move |ctx: Ctx<'_>, request: String| {
                        let started = Instant::now();
                        let image = serde_json::from_str(&request)
                            .map_err(|_| "`fetchImage` needs a URL, and text for each header and the body".to_owned())
                            .and_then(|request| {
                                let limit = FETCH_LIMIT.saturating_sub(waited.get());

                                Handle::current().block_on(access.fetch_image(request, limit))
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
fn date(value: &str, pattern: &str, timezone: &str) -> Result<String, String> {
    if let Ok(date) = value.parse::<civil::Date>()
        && value.len() == 10
    {
        return Ok(date.strftime(pattern).to_string());
    }

    let time = if value == "now" {
        laravel::now().timestamp()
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
