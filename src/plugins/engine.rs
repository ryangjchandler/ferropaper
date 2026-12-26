use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use laravel::http::client;
use laravel::time::{Timestamp, civil};
use rquickjs::convert::List;
use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Module, Object, Promise, Runtime};
use tokio::runtime::Handle;

use super::compiler::Compiled;

/// How long a plugin's own code may run, not counting time spent waiting for responses.
const TIME_LIMIT: Duration = Duration::from_secs(1);
/// How long a plugin may wait for all of its responses.
const FETCH_LIMIT: Duration = Duration::from_secs(10);
const MEMORY_LIMIT: usize = 32 * 1024 * 1024;

/// Call one of the prelude's functions with a plugin's exports. This blocks, and needs a Tokio runtime for `fetch`.
pub fn call(
    filename: &str,
    plugin: &Compiled,
    function: &str,
    timezone: &str,
    screen: &str,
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

    context.with(|ctx| {
        let run = || -> rquickjs::Result<String> {
            let globals = ctx.globals();
            let timezone = timezone.to_owned();
            globals.set(
                "date",
                Function::new(ctx.clone(), move |ctx: Ctx<'_>, value: String, pattern: String| {
                    date(&value, &pattern, &timezone).map_err(|message| Exception::throw_message(&ctx, &message))
                })?,
            )?;
            globals.set(
                "__fetch",
                Function::new(ctx.clone(), move |ctx: Ctx<'_>, url: String, headers: String| {
                    let started = Instant::now();
                    let response = fetch(&url, &headers, FETCH_LIMIT.saturating_sub(waited.get()));
                    waited.set(waited.get() + started.elapsed());

                    response.map_err(|message| Exception::throw_message(&ctx, &message))
                })?,
            )?;
            ctx.eval::<(), _>(include_str!("prelude.js"))?;

            let (module, evaluated) = Module::declare(ctx.clone(), filename, plugin.code.as_str())?.eval()?;
            evaluated.finish::<()>()?;

            let screen = ctx.json_parse(screen)?;
            let exports: Object = module.namespace()?;

            globals
                .get::<_, Function>(function)?
                .call::<_, Promise>((exports, screen, data))?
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

fn fetch(url: &str, headers: &str, limit: Duration) -> Result<List<(u16, String)>, String> {
    // A URL can hold an API key and the error is shown on a public page, so only name the host...
    let host = url
        .split('/')
        .nth(2)
        .unwrap_or("the server")
        .split('@')
        .next_back()
        .unwrap_or_default();
    let headers: HashMap<String, String> =
        serde_json::from_str(headers).map_err(|_| "Each header must be text".to_owned())?;

    let mut request = client::get(url).timeout(limit);
    for (name, value) in headers {
        request = request.header(&name, value);
    }

    match Handle::current().block_on(async { request.await }) {
        Ok(response) => Ok(List((response.status().as_u16(), response.text().into_owned()))),
        Err(client::Error::Connection(error)) if error.is_timeout() => Err(format!("{host} took too long to respond")),
        Err(_) => Err(format!("Couldn't get a response from {host}")),
    }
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
