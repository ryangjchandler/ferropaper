use app::plugins::{self, Access, Drawing, Permissions, Secret, Settings};
use app::screen::{self, Canvas, Part};
use laravel::http::{Method, client};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Map, Value};

async fn run(source: &str) -> Result<Drawing, String> {
    let access = Access {
        hosts: [
            "example.com".to_owned(),
            "other.example".to_owned(),
            "169.254.169.254".to_owned(),
        ]
        .into(),
        secrets: vec![
            Secret {
                name: "TOKEN".to_owned(),
                host: "example.com".to_owned(),
                value: Some("hunter2".to_owned()),
            },
            Secret {
                name: "UNSET".to_owned(),
                host: "example.com".to_owned(),
                value: None,
            },
        ],
    };

    plugins::draw("demo.tsx".to_owned(), source.to_owned(), access, Map::new(), (800, 480))
        .await
        .unwrap()
        .map(|(drawing, _)| drawing)
}

async fn draw(source: &str) -> Result<Vec<u8>, String> {
    let Drawing::Elements(elements) = run(source).await? else {
        panic!("the plugin should draw something");
    };
    let part = Part {
        x: 0,
        y: 0,
        width: 800,
        height: 480,
        elements,
    };

    Ok(screen::render(&Canvas::default(), &[part]).unwrap())
}

async fn error(source: &str) -> String {
    draw(source).await.expect_err("the plugin should fail")
}

/// The smallest box around everything black, as left, top, right and bottom.
fn ink(png: &[u8]) -> Option<(usize, usize, usize, usize)> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut bytes).unwrap();
    assert_eq!((info.width, info.height), (800, 480));
    assert_eq!(info.bit_depth, png::BitDepth::One);

    (0..800 * 480)
        .filter(|pixel| bytes[pixel / 8] >> (7 - pixel % 8) & 1 == 0)
        .map(|pixel| (pixel % 800, pixel / 800))
        .fold(None, |bounds, (x, y)| {
            let (left, top, right, bottom) = bounds.unwrap_or((x, y, x, y));

            Some((left.min(x), top.min(y), right.max(x), bottom.max(y)))
        })
}

#[laravel::test]
async fn components_share_out_the_screen(_app: Application) {
    // Two thirds of the 720 pixels left after padding and the gap, on the right...
    let screen = draw(
        "export const render = () => (
            <Row padding={30} gap={20}>
                <Column grow={1} />
                <Column grow={2} background=\"black\" />
            </Row>
        );",
    )
    .await
    .unwrap();

    assert_eq!(ink(&screen), Some((290, 30, 769, 449)));

    let screen = draw(
        "const Bar = ({ percent }: { percent: number }) => (
            <Column width={200} height={10}>
                <Column width={`${percent}%`} height={10} background=\"black\" />
            </Column>
        );
        export const render = () => <Column align=\"end\" justify=\"center\"><Bar percent={25} /></Column>;",
    )
    .await
    .unwrap();

    assert_eq!(ink(&screen), Some((600, 235, 649, 244)));
}

#[laravel::test]
async fn text_wraps_inside_its_container(_app: Application) {
    let text = |width: u32| {
        format!(
            "export const render = () => (
                <Row><Column width={{{width}}}><Text size={{20}}>{{'wide '.repeat(12)}}</Text></Column></Row>
            );"
        )
    };
    let (_, _, right, one_line) = ink(&draw(&text(780)).await.unwrap()).unwrap();
    assert!(right > 300);

    let (_, _, right, wrapped) = ink(&draw(&text(150)).await.unwrap()).unwrap();
    assert!((100..150).contains(&right), "text reached {right}");
    // Three words fit on each line, and lines are 25 pixels apart...
    assert_eq!(wrapped - one_line, 75);
}

#[laravel::test]
async fn markup_in_text_is_escaped(_app: Application) {
    let screen = draw("export const render = () => <Text>{'Fish & <Chips>'}{false}{null}</Text>;").await;

    assert!(ink(&screen.unwrap()).is_some());
}

#[laravel::test]
async fn dates_use_the_display_time_zone(app: Application) {
    app.travel_to("2026-07-01T23:30:00Z".parse::<Timestamp>().unwrap());

    let shows = |date: &str, pattern: &str| {
        format!("export function render() {{ throw new Error(date('{date}', '{pattern}')); }}")
    };

    assert!(error(&shows("now", "%H:%M")).await.ends_with(" 23:30"));
    assert!(error(&shows("2026-12-27", "%A")).await.ends_with(" Sunday"));
    assert!(error(&shows("soon", "%A")).await.contains("`soon` is not a date"));
}

#[laravel::test]
async fn errors_point_at_the_line_that_was_written(_app: Application) {
    let message = error(
        "// A comment\n\ninterface Data { current?: { temperature: number } }\n\nexport function render() {
    const data: Data = {};

    return (
        <Column>
            <Text>Fine</Text>
            <Text>{data.current.temperature}</Text>
        </Column>
    );
}",
    )
    .await;
    assert!(message.starts_with("demo.tsx:11:"), "{message}");
    assert!(message.contains("temperature"), "{message}");

    let message = error("export const render = () => (\n    <Column>\n        <Text>Hello</Column>\n);").await;
    assert!(message.starts_with("demo.tsx:3:"), "{message}");
}

#[laravel::test]
async fn mistakes_are_explained(_app: Application) {
    for (body, expected) in [
        ("<Column>Loose</Column>", "Put text inside <Text>"),
        ("<Row gap=\"big\" />", "<Row> has an invalid `gap`"),
        ("<Row colour=\"black\" />", "<Row> has an invalid `colour`"),
        ("<Row><rect /></Row>", "Put <rect> inside <svg>"),
        ("<svg><Text>Hi</Text></svg>", "<Text> can't go inside SVG"),
        ("null", "nothing to draw"),
    ] {
        let message = error(&format!("export const render = () => {body};")).await;

        assert!(message.contains(expected), "{message}");
    }

    assert!(
        error("export const data = () => 1;")
            .await
            .contains("export a `render`")
    );
}

#[laravel::test]
async fn a_plugin_can_skip_its_turn(app: Application) {
    let http = client::fake().with("example.com/*", json!([]));
    let render = "export const render = (trains) => trains.length ? <Row /> : skip('No trains today');";
    let data = "export async function data() {
        const trains = await (await fetch('https://example.com/trains')).json();
        if (!trains.length) skip();
        return trains;
    } export const render = () => <Row />;";

    for (source, reason) in [
        (format!("export const data = () => []; {render}"), "No trains today"),
        (data.to_owned(), "It has nothing to show"),
        // The second time comes from what was stored...
        (data.to_owned(), "It has nothing to show"),
    ] {
        assert_eq!(run(&source).await, Ok(Drawing::Skipped(reason.to_owned())));
    }
    http.assert_sent_count(1);
    drop(http);

    app.travel(6.minutes());
    let _http = client::fake().with("example.com/*", json!(["09:15"]));
    assert!(matches!(run(data).await, Ok(Drawing::Elements(_))));
}

#[laravel::test]
async fn runaway_plugins_are_stopped(_app: Application) {
    for body in [
        "while (true) {}",
        "while (true) { try { while (true) {} } catch {} }",
        "/^(a+)+$/.test('a'.repeat(40) + 'b');",
    ] {
        let message = error(&format!("export function render() {{ {body} }}")).await;

        assert!(message.contains("ran for more than 1 second"), "{message}");
    }

    for body in [
        "const all = []; while (true) all.push('x'.repeat(100000) + all.length);",
        "const again = () => again() + 1; again();",
        "let tree = <Row />; for (let i = 0; i < 5000; i++) tree = <Row>{tree}</Row>; return tree;",
    ] {
        error(&format!("export function render() {{ {body} }}")).await;
    }
}

#[laravel::test]
async fn data_is_fetched_once_until_it_expires(app: Application) {
    let http = client::fake().with("example.com/*", json!({ "width": 40 }));
    let source = "export const refresh = 600;
        export async function data() {
            const response = await fetch('https://example.com/size', { headers: { 'X-Key': 'secret' } });
            return response.json();
        }
        export const render = ({ width }) => <Row><Column width={width} background=\"black\" /></Row>;";

    for _ in 0..2 {
        assert_eq!(ink(&draw(source).await.unwrap()), Some((0, 0, 39, 479)));
    }
    http.assert_sent_count(1);
    http.assert_sent(|request| request.header("X-Key") == Some("secret"));

    app.travel(11.minutes());
    draw(source).await.unwrap();
    http.assert_sent_count(2);
}

#[laravel::test]
async fn a_failed_request_does_not_reveal_the_address(_app: Application) {
    let _http = client::fake().with("example.com/*", client::failed_connection());
    let message = error(
        "export async function data() { await fetch('https://user:pass@example.com/?key=secret'); }
        export const render = () => <Row />;",
    )
    .await;

    assert!(message.contains("example.com"), "{message}");
    assert!(!message.contains("secret") && !message.contains("pass"), "{message}");
}

/// Run code in a plugin's `data` function and return the text it throws.
async fn thrown(code: &str) -> String {
    error(&format!(
        "export async function data() {{ {code} }} export const render = () => <Row />;"
    ))
    .await
}

#[laravel::test]
async fn secrets_are_sent_but_never_seen(_app: Application) {
    let http = client::fake().with("example.com/*", |request: &client::Request| {
        client::response().body(request.header("authorization").unwrap_or_default().to_owned())
    });

    // The site repeats the secret, which the plugin still doesn't see...
    let message = thrown(
        "const token = secret('TOKEN');
        const response = await fetch('https://example.com/', {
            method: 'POST', headers: { Authorization: `Bearer ${token}` }, body: 'hello',
        });
        throw new Error([token, await response.text()].join(' and '));",
    )
    .await;

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.body() == b"hello"
            && request.header("authorization") == Some("Bearer hunter2")
    });
    assert!(
        message.ends_with("{{secret:TOKEN}} and Bearer {{secret:TOKEN}}"),
        "{message}"
    );
}

#[laravel::test]
async fn secrets_only_go_to_their_own_host_over_https(_app: Application) {
    let http = client::fake();

    for url in [
        "https://other.example/",
        "http://example.com/",
        "https://example.com@other.example/",
    ] {
        let message = thrown(&format!(
            "await fetch('{url}', {{ headers: {{ 'X-Key': secret('TOKEN') }} }});"
        ))
        .await;

        assert!(message.contains("only be sent to https://example.com"), "{message}");
    }
    http.assert_nothing_sent();

    assert!(thrown("secret('UNSET')").await.contains("Set PLUGIN_UNSET"));
    assert!(thrown("secret('APP_KEY')").await.contains("Add APP_KEY to `secrets`"));
}

#[laravel::test]
async fn plugins_only_contact_hosts_they_are_allowed_to(_app: Application) {
    let http = client::fake().with(
        "example.com/away",
        client::response()
            .status(302)
            .header("location", "https://evil.example/"),
    );

    for url in [
        "https://evil.example/",
        "https://example.com.evil.example/",
        "https://example.com@evil.example/",
        "https://example.com:8443/",
        "https://example.com/away",
    ] {
        let message = thrown(&format!("await fetch('{url}');")).await;

        assert!(message.contains("isn't allowed to contact"), "{message}");
    }
    http.assert_sent_count(1);
}

#[laravel::test]
async fn redirects_to_another_host_drop_headers(_app: Application) {
    let http = client::fake()
        .with(
            "example.com/start",
            client::response().status(302).header("location", "/next"),
        )
        .with(
            "example.com/next",
            client::response()
                .status(302)
                .header("location", "https://other.example/end"),
        )
        .with("other.example/end", "arrived");

    let message = thrown(
        "const response = await fetch('https://example.com/start', { headers: { 'X-Key': secret('TOKEN') } });
        throw new Error(await response.text());",
    )
    .await;

    assert!(message.ends_with("arrived"), "{message}");
    http.assert_sent(|request| request.url().ends_with("/next") && request.header("x-key") == Some("hunter2"));
    http.assert_sent(|request| request.url().ends_with("/end") && request.header("x-key").is_none());
}

#[test]
fn permissions_are_read_without_running_the_plugin() {
    let requested = |source: &str| Permissions::requested("demo.tsx", source);

    let permissions = requested(
        "while (true) {}
        export const permissions = {
            hosts: ['example.com', '192.168.1.10:8123'], 'secrets': { API_TOKEN: 'example.com' },
        } satisfies Permissions;",
    )
    .unwrap();
    assert_eq!(
        permissions.hosts,
        ["192.168.1.10:8123".to_owned(), "example.com".to_owned()].into()
    );
    assert_eq!(permissions.secrets["API_TOKEN"], "example.com");

    assert_eq!(requested("const permissions = 1;"), Ok(Permissions::default()));

    // Anything that could read differently from how it's used is refused...
    for (value, expected) in [
        ("{ hosts: [host] }", "demo.tsx:1:38: Write `permissions` out in full"),
        ("{ hosts: [`${a}.com`] }", "Write `permissions` out in full"),
        ("{ ...more }", "Write `permissions` out in full"),
        ("{ host: ['example.com'] }", "unknown field `host`"),
        ("{ hosts: ['https://example.com'] }", "must be only a host"),
        ("{ hosts: ['example.com/path'] }", "must be only a host"),
        ("{ hosts: ['good.example@evil.example'] }", "must be only a host"),
        ("{ hosts: ['ex\u{0430}mple.com'] }", "must be only a host"),
        ("{ hosts: ['example.com\\n'] }", "must be only a host"),
        ("{ hosts: ['*'] , secrets: { 'A B': '*' } }", "must be"),
        ("{ secrets: { API_TOKEN: 'example.com' } }", "add that to `hosts` too"),
    ] {
        let message = requested(&format!("export const permissions = {value};")).unwrap_err();

        assert!(message.contains(expected), "{value}: {message}");
    }
}

#[test]
fn settings_fall_back_to_defaults_that_fit() {
    let declared = |source: &str| Settings::declared("demo.tsx", source);
    let settings = declared(
        "export const settings = {
            unit: { label: 'Unit', default: 'c', options: { c: 'Celsius', f: 'Fahrenheit' } },
            offset: { label: 'Offset', default: -1.5, min: -2, max: 2 },
            name: { label: 'Name', default: 'Home' },
        } satisfies Settings;",
    )
    .unwrap();

    // An update can remove a setting or change what fits it after something was chosen...
    let values = settings.values(&json!({ "unit": "k", "offset": 2, "name": 5, "gone": "x" }));
    assert_eq!(Value::from(values), json!({ "unit": "c", "offset": 2, "name": "Home" }));

    for (field, expected) in [
        ("{ label: 'A' }", "missing field `default`"),
        ("{ label: 'A', default: true }", "Write `settings` out in full"),
        ("{ label: 'A', default: ['x'] }", "`default` must be text or a number"),
        (
            "{ label: 'A', default: 'x', options: { y: 'Y' } }",
            "Choose one of the options",
        ),
        ("{ label: 'A', default: 3, max: 2 }", "Enter 2 or less"),
        ("{ label: ' ', default: 3 }", "`label` is empty"),
    ] {
        let message = declared(&format!("export const settings = {{ a: {field} }};")).unwrap_err();

        assert!(message.contains(expected), "{field}: {message}");
    }
}

#[laravel::test]
async fn responses_have_a_size_limit(_app: Application) {
    let limit = 5 * 1024 * 1024;
    let _http = client::fake()
        .with("example.com/most", "x".repeat(limit))
        .with("example.com/more", "x".repeat(limit + 1));

    let read = |path: &str| {
        format!(
            "const response = await fetch('https://example.com/{path}'); throw new Error((await response.text()).length);"
        )
    };

    assert!(thrown(&read("most")).await.ends_with(&limit.to_string()));
    assert!(thrown(&read("more")).await.contains("sent more than 5 MB"));
}

#[laravel::test]
async fn cloud_credentials_are_out_of_reach(_app: Application) {
    let http = client::fake();
    let message = thrown("await fetch('http://169.254.169.254/latest/meta-data/');").await;

    assert!(message.contains("can't contact 169.254.169.254"), "{message}");
    http.assert_nothing_sent();
}
