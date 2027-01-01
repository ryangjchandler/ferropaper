//! Runs one plugin once, for the npm package. JavaScript gives it a job, answers its requests and takes the result.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use engine::screen::{self, Canvas, Part};
use engine::{
    Access, Call, Drawing, Drawn, Failure, Hop, Message, Permissions, Received, Settings, Transport, WebhookKind,
    compiler, image_to_data_url,
};
use jiff::Timestamp;
use serde::Deserialize;
use serde_json::{Map, Value, json};

#[derive(Deserialize)]
struct Job {
    filename: String,
    source: String,
    width: u32,
    height: u32,
    page: u32,
    is_widget: bool,
    timezone: String,
    /// Text is read the way the command line writes it.
    settings: Map<String, Value>,
    secrets: BTreeMap<String, String>,
    previous: Value,
    device: Value,
    /// Whether the status bar says when the screen was updated, so that the plugin doesn't.
    bar_says_updated: bool,
    bit_depth: u8,
}

fn main() {
    let job: Job = serde_json::from_slice(&host::job()).expect("JavaScript writes valid jobs");
    let messages = Rc::new(RefCell::new(Vec::new()));
    let mut output = Map::new();

    if let Err(problem) = run(&job, &messages, &mut output) {
        output.insert("problem".to_owned(), problem.into());
    }
    output.insert("messages".to_owned(), json!(messages.take()));
    host::finish(&serde_json::to_vec(&output).expect("maps are always valid JSON"));
}

fn run(job: &Job, messages: &Rc<RefCell<Vec<Message>>>, output: &mut Map<String, Value>) -> Result<(), String> {
    let (filename, source) = (job.filename.as_str(), job.source.as_str());
    let compiled = compiler::compile(filename, source)?;
    let permissions = Permissions::requested(filename, source)?;
    let settings = choose(&Settings::declared(filename, source)?, &job.settings)?;
    let webhook = match (WebhookKind::declared(filename, source)?, host::webhook()) {
        (Some(WebhookKind::Data), Some(sent)) => {
            serde_json::from_slice(&sent).map_err(|error| format!("The webhook's data isn't JSON: {error}"))?
        }
        (Some(WebhookKind::Image), Some(sent)) => image_to_data_url(&sent)?.into(),
        (None, Some(_)) => return Err(format!("{filename}: This plugin has no `webhook`")),
        (_, None) => Value::Null,
    };

    let mut screen = json!({
        "width": job.width,
        "height": job.height,
        "timezone": job.timezone,
        "settings": settings,
        "webhook": webhook,
    });
    if job.is_widget {
        screen["device"] = job.device.clone();
    }

    let access = Arc::new(Access::with_secrets(permissions, &settings, |name| {
        job.secrets.get(name).cloned()
    }));
    let transport: Arc<dyn Transport> = Arc::new(host::JavaScript);
    let now = Timestamp::now();
    let call = Call {
        filename,
        plugin: &compiled,
        access: &access,
        transport: &transport,
        now,
        timezone: &job.timezone,
        screen: &screen.to_string(),
        messages,
    };

    let fetched = call.fetch(&job.previous)?;
    output.insert("refresh".to_owned(), fetched.refresh.into());
    if fetched.has_data && fetched.data["__skip"].is_null() {
        output.insert("data".to_owned(), fetched.data.clone());
    }

    let size = (job.width, job.height);
    let Drawn { drawing, pages, width } = if job.is_widget {
        call.widget(&fetched.data, size, now)?
    } else {
        let updated = (fetched.has_data && !job.bar_says_updated).then_some(now);

        call.render(&fetched.data, size, job.page, updated)?
    };
    let elements = match drawing {
        Drawing::Elements(elements) => elements,
        Drawing::Skipped(reason) => {
            output.insert("skipped".to_owned(), reason.into());

            return Ok(());
        }
    };
    if width == 0 {
        output.insert("skipped".to_owned(), "It takes up no room".into());

        return Ok(());
    }

    output.insert("pages".to_owned(), pages.into());
    output.insert("width".to_owned(), width.into());
    output.insert("elements".to_owned(), elements.clone().into());
    let canvas = Canvas {
        width,
        height: job.height,
        bit_depth: job.bit_depth,
        ..Canvas::default()
    };
    let part = Part {
        x: 0,
        y: 0,
        width,
        height: job.height,
        elements,
    };
    host::picture(&screen::render(&canvas, &[part]).map_err(|error| format!("{filename}: {error}"))?);

    Ok(())
}

/// The value of every setting, after checking those that were chosen.
fn choose(settings: &Settings, choices: &Map<String, Value>) -> Result<Map<String, Value>, String> {
    let choices = choices
        .iter()
        .map(|(name, value)| Ok((name.clone(), settings.read(name, value)?)))
        .collect::<Result<Map<_, _>, String>>()?;

    Ok(settings.values(&choices.into()))
}

/// What npm/engine.js provides. Everything that crosses over is a run of bytes, and JavaScript keeps the longer ones until
/// there's room for them here.
mod host {
    use super::{Failure, Hop, Received, Transport, Value, json};

    #[cfg(target_os = "wasi")]
    #[link(wasm_import_module = "ferropaper")]
    unsafe extern "C" {
        /// Returns the length of an input, or -1 if there isn't one.
        fn length(input: u32) -> i32;
        fn read(input: u32, into: *mut u8);
        fn write(output: u32, from: *const u8, length: usize);
        /// Waits for a response, which is then an input.
        fn send(request: *const u8, length: usize);
    }

    // Only so that the rest can be checked and linted with everything else.
    #[cfg(not(target_os = "wasi"))]
    mod elsewhere {
        pub unsafe fn length(_: u32) -> i32 {
            unimplemented!("this only runs as WebAssembly")
        }
        pub unsafe fn read(_: u32, _: *mut u8) {}
        pub unsafe fn write(_: u32, _: *const u8, _: usize) {}
        pub unsafe fn send(_: *const u8, _: usize) {}
    }
    #[cfg(not(target_os = "wasi"))]
    use elsewhere::{length, read, send, write};

    const JOB: u32 = 0;
    const WEBHOOK: u32 = 1;
    const RESPONSE: u32 = 2;
    const RESPONSE_BODY: u32 = 3;
    const RESULT: u32 = 0;
    const PICTURE: u32 = 1;

    fn input(input: u32) -> Option<Vec<u8>> {
        // SAFETY: JavaScript writes exactly as many bytes as it said there are.
        unsafe {
            let mut bytes = vec![0; usize::try_from(length(input)).ok()?];
            read(input, bytes.as_mut_ptr());

            Some(bytes)
        }
    }

    fn output(output: u32, bytes: &[u8]) {
        // SAFETY: JavaScript copies the bytes before it returns.
        unsafe { write(output, bytes.as_ptr(), bytes.len()) }
    }

    pub fn job() -> Vec<u8> {
        input(JOB).expect("there's always a job")
    }

    pub fn webhook() -> Option<Vec<u8>> {
        input(WEBHOOK)
    }

    pub fn finish(result: &[u8]) {
        output(RESULT, result);
    }

    pub fn picture(png: &[u8]) {
        output(PICTURE, png);
    }

    pub struct JavaScript;

    impl Transport for JavaScript {
        fn send(&self, hop: &Hop) -> Result<Received, Failure> {
            let request = json!({
                "method": hop.method,
                "url": hop.url.as_str(),
                "headers": hop.headers,
                "body": hop.body,
                "milliseconds": hop.limit.as_millis() as u64,
            })
            .to_string();
            // SAFETY: JavaScript copies the request before it returns.
            unsafe { send(request.as_ptr(), request.len()) };

            let response = input(RESPONSE).unwrap_or_default();
            let response: Value = serde_json::from_slice(&response).unwrap_or_default();
            if let Some(problem) = response["problem"].as_str() {
                return Err(Failure::Other(problem.to_owned()));
            }
            if response["timed_out"] == true {
                return Err(Failure::TimedOut);
            }
            let Some(status) = response["status"].as_u64() else {
                return Err(Failure::Unreachable);
            };
            let body = input(RESPONSE_BODY).unwrap_or_default();
            if body.len() > hop.max_bytes {
                return Err(Failure::TooLarge);
            }

            Ok(Received {
                status: status as u16,
                location: response["location"].as_str().map(ToOwned::to_owned),
                body,
            })
        }
    }
}
