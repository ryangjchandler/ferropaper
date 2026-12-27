use app::models::{Device, PluginApproval};
use app::plugins::Permissions;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

const MAC: &str = "A4:CF:12:9B:03:7E";

async fn set_up(app: &Application, mac: &str) -> Value {
    app.get("/api/setup").header("ID", mac).await.assert_ok().json()
}

#[laravel::test]
async fn a_new_device_can_set_itself_up_and_fetch_a_screen(app: Application) {
    let setup = set_up(&app, MAC).await;

    // The firmware ignores the API key unless the body repeats the 200...
    assert_eq!(setup["status"], 200);
    assert_eq!(setup["friendly_id"].as_str().unwrap().len(), 6);

    let display = app
        .get("/api/display")
        .header("ID", MAC)
        .header("Access-Token", setup["api_key"].as_str().unwrap())
        .await;

    display
        .assert_ok()
        .assert_json(json!({ "status": 0, "reset_firmware": false, "update_firmware": false }));

    // The firmware reads a string as zero and wakes again at once...
    display.assert_json_path_where("refresh_rate", |rate: u32| rate >= 60);

    // It keeps 31 characters of the name and expires images by the trailing timestamp...
    display.assert_json_path_where("filename", |name: String| {
        let timestamp = name.rsplit('-').next().unwrap();

        name.len() <= 31 && timestamp.len() == 10 && timestamp.parse::<u32>().is_ok()
    });

    let body: Value = display.json();
    let image = app.get(body["image_url"].as_str().unwrap()).await;

    image.assert_ok().assert_header("content-type", "image/png");
    assert!(image.bytes().len() <= 90_000);
}

#[laravel::test]
async fn setting_up_again_keeps_the_same_credentials(app: Application) {
    let first = set_up(&app, MAC).await;
    let again = set_up(&app, &MAC.to_lowercase()).await;
    let other = set_up(&app, "A4:CF:12:9B:03:7F").await;

    assert_eq!(first["api_key"], again["api_key"]);
    assert_eq!(first["friendly_id"], again["friendly_id"]);
    assert_ne!(first["api_key"], other["api_key"]);
    app.assert_database_count("devices", 2).await;
}

#[laravel::test]
async fn setup_needs_a_mac_address(app: Application) {
    app.get("/api/setup").await.assert_status(422);
    app.get("/api/setup").header("ID", "not-a-mac").await.assert_status(422);
    app.assert_database_count("devices", 0).await;
}

#[laravel::test]
async fn a_device_needs_its_own_api_key(app: Application) -> laravel::Result<()> {
    set_up(&app, MAC).await;
    set_up(&app, "A4:CF:12:9B:03:7F").await;

    let device = Device::query()
        .filter(Device::mac_address.eq(MAC))
        .first_or_fail()
        .await?;
    let other = Device::query()
        .filter(Device::mac_address.ne(MAC))
        .first_or_fail()
        .await?;
    let swapped_case: String = device
        .api_key
        .chars()
        .map(|c| {
            if c.is_lowercase() {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();

    for key in ["", &other.api_key, &swapped_case] {
        app.get("/api/display")
            .header("ID", MAC)
            .header("Access-Token", key)
            .await
            .assert_status(401);
        app.post("/api/log")
            .header("ID", MAC)
            .header("Access-Token", key)
            .json(json!({ "logs": [] }))
            .await
            .assert_status(401);
    }

    app.get("/api/display").header("ID", MAC).await.assert_status(401);

    Ok(())
}

#[laravel::test]
async fn a_device_can_upload_logs(app: Application) {
    let setup = set_up(&app, MAC).await;

    app.post("/api/log")
        .header("ID", MAC)
        .header("Access-Token", setup["api_key"].as_str().unwrap())
        .json(json!({ "logs": [{ "message": "Receiving failed. Read: 0", "battery_voltage": 4.1 }] }))
        .await
        .assert_no_content();
}

async fn check_in(app: &Application, setup: &Value) -> Value {
    app.get("/api/display")
        .header("ID", MAC)
        .header("Access-Token", setup["api_key"].as_str().unwrap())
        .header("Model", "x")
        .header("Width", "1872")
        .header("Height", "1404")
        .await
        .assert_ok()
        .json()
}

#[laravel::test]
async fn the_home_page_shows_what_each_device_was_sent(app: Application) {
    app.travel_to("2026-07-01T17:30:20Z".parse::<Timestamp>().unwrap());

    let setup = set_up(&app, MAC).await;
    let home = app.get("/").await;

    home.assert_inertia()
        .component("Devices/Index")
        .equals("devices.0.friendly_id", &setup["friendly_id"])
        .equals("devices.0.last_screen_url", Value::Null)
        .equals("devices.0.seconds_since_seen", Value::Null)
        .equals("devices.0.plugin_error", Value::Null);

    let display = check_in(&app, &setup).await;
    let screen = format!("/api/screens/{}", display["filename"].as_str().unwrap());
    let sent = app.get(&screen).await.assert_ok().bytes().to_vec();

    app.travel(5.minutes());

    let home = app.get("/").await;

    home.assert_inertia()
        .equals("devices.0.last_screen_url", &screen)
        .equals("devices.0.seconds_since_seen", 300)
        .equals("devices.0.model", "x")
        .equals("devices.0.width", 1872)
        .equals("devices.0.height", 1404);

    // The clock has moved on, but the page still shows what the device was sent...
    assert_eq!(app.get(&screen).await.bytes().to_vec(), sent);
    assert_ne!(app.get("/api/previews/clock").await.bytes().to_vec(), sent);

    // Either one lets a visitor act as the device...
    assert!(!home.text().contains(MAC));
    assert!(!home.text().contains(setup["api_key"].as_str().unwrap()));
}

#[laravel::test]
async fn an_unchanged_screen_keeps_its_filename(app: Application) {
    app.travel_to("2026-07-01T17:30:20Z".parse::<Timestamp>().unwrap());

    let setup = set_up(&app, MAC).await;
    let first = check_in(&app, &setup).await;

    app.travel(30.seconds());
    assert_eq!(check_in(&app, &setup).await["filename"], first["filename"]);

    app.travel(30.seconds());
    assert_ne!(check_in(&app, &setup).await["filename"], first["filename"]);
}

fn showing_weather() -> Application {
    app::testing::configure().with_env("DISPLAY_PLUGIN", "weather").create()
}

#[laravel::test(app = showing_weather)]
async fn a_device_keeps_its_last_screen_when_a_plugin_fails(app: Application) {
    let days = |value: Value| json!([value, value, value, value, value]);
    let forecast = json!({
        "current": { "temperature_2m": 7.4, "apparent_temperature": 3.1, "weather_code": 2, "wind_speed_10m": 14.0 },
        "daily": {
            "time": ["2026-12-26", "2026-12-27", "2026-12-28", "2026-12-29", "2026-12-30"],
            "weather_code": days(json!(61)),
            "temperature_2m_max": days(json!(12.6)),
            "temperature_2m_min": days(json!(-6.8)),
            "precipitation_probability_max": days(Value::Null),
        },
    });
    let setup = set_up(&app, MAC).await;
    allow(&app, "weather", WEATHER_REQUEST).await;

    let http = client::fake().with("api.open-meteo.com/*", forecast);
    let first = check_in(&app, &setup).await;
    check_in(&app, &setup).await;
    http.assert_sent_count(1);
    drop(http);

    app.travel(16.minutes());

    let _http = client::fake().with("api.open-meteo.com/*", 503);
    assert_eq!(check_in(&app, &setup).await["filename"], first["filename"]);

    let home = app.get("/").await;
    assert!(home.text().contains("status 503"));
}

async fn set_refresh_rate(app: &Application, setup: &Value, seconds: &str) -> TestResponse {
    let friendly_id = setup["friendly_id"].as_str().unwrap();

    app.put(format!("/devices/{friendly_id}/refresh-rate"))
        .from("/")
        .form([("refresh_rate", seconds)])
        .await
}

#[laravel::test(app = in_london)]
async fn each_device_has_its_own_refresh_rate(app: Application) {
    app.travel_to("2026-07-01T12:00:00Z".parse::<Timestamp>().unwrap());

    let setup = set_up(&app, MAC).await;
    let other = set_up(&app, "A4:CF:12:9B:03:7F").await;
    set_refresh_rate(&app, &other, "60").await;
    set_refresh_rate(&app, &setup, "3600")
        .await
        .assert_redirect_back_without_errors();
    assert_eq!(check_in(&app, &setup).await["refresh_rate"], 3600);

    // The device still sleeps for the hour it was told, whatever is chosen meanwhile...
    set_refresh_rate(&app, &setup, "300").await;
    app.travel(59.minutes());
    app.get("/")
        .await
        .assert_inertia()
        .equals("devices.0.refresh_rate", 300)
        .equals("devices.0.next_check_in", "14:00")
        .equals("devices.0.is_overdue", false)
        .equals("devices.1.refresh_rate", 60);

    app.travel(8.minutes());
    app.get("/")
        .await
        .assert_inertia()
        .equals("devices.0.next_check_in", Value::Null)
        .equals("devices.0.is_overdue", true);

    assert_eq!(check_in(&app, &setup).await["refresh_rate"], 300);

    for seconds in ["59", "86401", "often"] {
        set_refresh_rate(&app, &setup, seconds)
            .await
            .assert_redirect_back_with_errors(&["refresh_rate"]);
    }

    // Quiet hours win over the refresh rate...
    set_refresh_rate(&app, &setup, "86400").await;
    set_quiet_hours(&app, &setup, "14:00", "15:07").await;
    assert_eq!(check_in(&app, &setup).await["refresh_rate"], 3600);
}

/// Allow whatever a plugin asks for, as someone would after reading it on the home page.
async fn allow(app: &Application, plugin: &str, request: &str) -> TestResponse {
    app.put(format!("/plugins/{plugin}/approval"))
        .from("/")
        .form([("request", request)])
        .await
}

const WEATHER_REQUEST: &str = r#"{"hosts":["api.open-meteo.com"],"secrets":{}}"#;

#[laravel::test]
async fn a_plugin_waits_to_be_allowed(app: Application) {
    let http = client::fake();
    let setup = set_up(&app, MAC).await;
    let clock = check_in(&app, &setup).await;
    set_plugin(&app, &setup, "weather").await;

    // Until then the device keeps its last screen...
    assert_eq!(check_in(&app, &setup).await["filename"], clock["filename"]);
    app.get("/")
        .await
        .assert_inertia()
        .equals("permission_requests.weather.request", WEATHER_REQUEST)
        .equals("permission_requests.weather.hosts.0.is_new", false)
        .equals("devices.0.plugin_error", Value::Null)
        .equals("approvals", json!([]));

    // Only what the plugin asks for now can be allowed...
    for (plugin, request) in [
        ("weather", r#"{"hosts":["evil.example"],"secrets":{}}"#),
        ("github", WEATHER_REQUEST),
        ("nothing", WEATHER_REQUEST),
    ] {
        allow(&app, plugin, request)
            .await
            .assert_redirect_back_with_errors(&["request"]);
    }
    http.assert_nothing_sent();

    allow(&app, "weather", WEATHER_REQUEST)
        .await
        .assert_redirect_back_without_errors();
    app.get("/")
        .await
        .assert_inertia()
        .equals("permission_requests", json!({}))
        .equals("approvals.0.plugin", "weather");
    http.assert_sent_count(1);

    app.delete("/plugins/weather/approval").from("/").await;
    app.get("/")
        .await
        .assert_inertia()
        .equals("permission_requests.weather.request", WEATHER_REQUEST);
}

#[laravel::test]
async fn a_plugin_that_asks_for_more_waits_again(app: Application) {
    let setup = set_up(&app, MAC).await;
    set_plugin(&app, &setup, "github").await;

    // As if an older version had only asked for the host...
    let permissions = Permissions {
        hosts: ["api.github.com".to_owned()].into(),
        ..Permissions::default()
    };
    create!(PluginApproval {
        plugin: "github",
        permissions
    })
    .await
    .unwrap();

    app.get("/")
        .await
        .assert_inertia()
        .equals("permission_requests.github.hosts.0.is_new", false)
        .equals("permission_requests.github.secrets.0.name", "GITHUB_TOKEN")
        .equals("permission_requests.github.secrets.0.is_new", true);
}

async fn set_settings(app: &Application, setup: &Value, plugin: &str, settings: &[(&str, &str)]) -> TestResponse {
    let friendly_id = setup["friendly_id"].as_str().unwrap();
    let form = settings
        .iter()
        .map(|(name, value)| (format!("settings[{name}]"), *value));

    app.put(format!("/devices/{friendly_id}/plugins/{plugin}/settings"))
        .from("/")
        .form(form.collect::<Vec<_>>())
        .await
}

#[laravel::test]
async fn each_device_has_its_own_plugin_settings(app: Application) {
    let http = client::fake();
    let setup = set_up(&app, MAC).await;
    let other = set_up(&app, "A4:CF:12:9B:03:7F").await;
    set_plugin(&app, &setup, "weather").await;
    set_plugin(&app, &other, "weather").await;
    allow(&app, "weather", WEATHER_REQUEST).await;

    set_settings(
        &app,
        &setup,
        "weather",
        &[("place", " Lima "), ("latitude", "-12.05"), ("longitude", "-77")],
    )
    .await
    .assert_redirect_back_without_errors();

    app.get("/")
        .await
        .assert_inertia()
        .equals("devices.0.settings.0.name", "place")
        .equals("devices.0.settings.0.value", "Lima")
        .equals("devices.0.settings.1.value", -12.05)
        .equals("devices.1.settings.0.value", "London");
    http.assert_sent(|request| request.url().contains("latitude=-12.05&longitude=-77&"));
    http.assert_sent(|request| request.url().contains("latitude=51.5085&longitude=-0.1257&"));

    set_settings(
        &app,
        &setup,
        "weather",
        &[("place", " "), ("latitude", "90.1"), ("longitude", "west")],
    )
    .await
    .assert_redirect_back_with_errors(&["settings.place", "settings.latitude", "settings.longitude"]);
    set_settings(&app, &setup, "calendar", &[("bankHolidays", "wales")])
        .await
        .assert_redirect_back_with_errors(&["settings.bankHolidays"]);
    set_settings(&app, &setup, "nothing", &[("place", "Lima")])
        .await
        .assert_status(404);

    // Changing the plugin and back keeps what was chosen...
    set_plugin(&app, &setup, "calendar").await;
    set_plugin(&app, &setup, "weather").await;
    app.get("/")
        .await
        .assert_inertia()
        .equals("devices.0.settings.0.value", "Lima");
}

async fn set_plugin(app: &Application, setup: &Value, plugin: &str) -> TestResponse {
    let friendly_id = setup["friendly_id"].as_str().unwrap();

    app.put(format!("/devices/{friendly_id}/plugin"))
        .from("/")
        .form([("plugin", plugin)])
        .await
}

#[laravel::test]
async fn each_device_shows_its_own_plugin(app: Application) {
    app.travel_to("2026-07-01T17:30:20Z".parse::<Timestamp>().unwrap());

    let setup = set_up(&app, MAC).await;
    let other = set_up(&app, "A4:CF:12:9B:03:7F").await;
    set_plugin(&app, &setup, "test-card")
        .await
        .assert_redirect_back_without_errors();
    set_plugin(&app, &other, "weather").await;
    allow(&app, "weather", WEATHER_REQUEST).await;

    let _http = client::fake().with("api.open-meteo.com/*", 503);

    let display = check_in(&app, &setup).await;
    let sent = app.get(display["image_url"].as_str().unwrap()).await;
    let expected = app.get("/api/previews/test-card").await;
    assert_eq!(sent.bytes().to_vec(), expected.bytes().to_vec());

    // One device's broken plugin doesn't affect the other...
    let home = app.get("/").await;
    assert!(home.text().contains("status 503"));
    home.assert_inertia()
        .equals(
            "plugins",
            json!([
                "calendar",
                "clock",
                "github",
                "hacker-news",
                "on-this-day",
                "sun-and-moon",
                "test-card",
                "weather",
            ]),
        )
        .equals("devices.0.plugin", "test-card")
        .equals("devices.0.plugin_error", Value::Null)
        .equals("devices.1.plugin", "weather");

    for plugin in ["", "nothing", "ferropaper.d", "../plugins/clock"] {
        set_plugin(&app, &setup, plugin)
            .await
            .assert_redirect_back_with_errors(&["plugin"]);
    }
}

fn in_london() -> Application {
    app::testing::configure()
        .with_env("DISPLAY_TIMEZONE", "Europe/London")
        .create()
}

async fn set_quiet_hours(app: &Application, setup: &Value, from: &str, until: &str) -> TestResponse {
    let friendly_id = setup["friendly_id"].as_str().unwrap();

    app.put(format!("/devices/{friendly_id}/quiet-hours"))
        .from("/")
        .form([("quiet_from", from), ("quiet_until", until)])
        .await
}

#[laravel::test(app = in_london)]
async fn a_device_sleeps_through_its_quiet_hours(app: Application) {
    let setup = set_up(&app, MAC).await;
    set_quiet_hours(&app, &setup, "23:00", "07:00")
        .await
        .assert_redirect_back_without_errors();

    // London is an hour ahead of UTC in July...
    for (time, refresh_rate) in [
        ("2026-07-01T21:59:59Z", 300),
        ("2026-07-01T22:00:00Z", 8 * 3600),
        ("2026-07-01T23:30:00Z", 6 * 3600 + 1800),
        ("2026-07-02T05:59:50Z", 60),
        ("2026-07-02T06:00:00Z", 300),
        // The clocks go forward this night, then back.
        ("2026-03-28T23:00:00Z", 7 * 3600),
        ("2026-10-24T22:00:00Z", 9 * 3600),
    ] {
        app.travel_to(time.parse::<Timestamp>().unwrap());
        assert_eq!(check_in(&app, &setup).await["refresh_rate"], refresh_rate, "at {time}");
    }

    // These don't cross midnight...
    set_quiet_hours(&app, &setup, "12:00", "13:30").await;

    for (time, refresh_rate) in [
        ("2026-07-01T10:59:00Z", 300),
        ("2026-07-01T11:00:00Z", 5400),
        ("2026-07-01T12:30:00Z", 300),
        ("2026-07-01T22:00:00Z", 300),
    ] {
        app.travel_to(time.parse::<Timestamp>().unwrap());
        assert_eq!(check_in(&app, &setup).await["refresh_rate"], refresh_rate, "at {time}");
    }
}

#[laravel::test(app = in_london)]
async fn the_home_page_shows_when_a_device_sleeps(app: Application) {
    app.travel_to("2026-07-01T21:58:00Z".parse::<Timestamp>().unwrap());

    let setup = set_up(&app, MAC).await;
    check_in(&app, &setup).await;
    set_quiet_hours(&app, &setup, "22:30", "07:00").await;

    // The device doesn't know about its new hours until it checks in...
    app.get("/")
        .await
        .assert_inertia()
        .equals("devices.0.quiet_hours", json!({ "from": "22:30", "until": "07:00" }))
        .equals("devices.0.asleep_until", Value::Null);

    check_in(&app, &setup).await;

    // ...and stays asleep when they're turned off.
    let friendly_id = setup["friendly_id"].as_str().unwrap();
    app.delete(format!("/devices/{friendly_id}/quiet-hours"))
        .from("/")
        .await
        .assert_redirect_back_without_errors();

    app.travel(8.hours());
    app.get("/")
        .await
        .assert_inertia()
        .equals("devices.0.quiet_hours", Value::Null)
        .equals("devices.0.asleep_until", "07:00")
        .equals("devices.0.is_overdue", false);

    app.travel(6.minutes());
    app.get("/")
        .await
        .assert_inertia()
        .equals("devices.0.asleep_until", Value::Null)
        .equals("devices.0.is_overdue", false);

    // A device's clock can be some way out after a long sleep.
    app.travel(45.minutes());
    app.get("/").await.assert_inertia().equals("devices.0.is_overdue", true);

    assert_eq!(check_in(&app, &setup).await["refresh_rate"], 300);
}

#[laravel::test]
async fn quiet_hours_need_two_different_times(app: Application) {
    let setup = set_up(&app, MAC).await;

    for (from, until, field) in [
        ("07:00", "07:00", "quiet_until"),
        ("", "07:00", "quiet_from"),
        ("23:00", "25:00", "quiet_until"),
    ] {
        set_quiet_hours(&app, &setup, from, until)
            .await
            .assert_redirect_back_with_errors(&[field]);
    }

    app.assert_database_has("devices", json!({ "quiet_from": null, "quiet_until": null }))
        .await;
}

#[laravel::test]
async fn a_check_in_records_the_device_readings(app: Application) {
    let setup = set_up(&app, MAC).await;

    // Each case is the headers sent, then the battery percentage, charging state and signal expected...
    for (headers, percent, charging, signal) in [
        (
            &[("Battery-Voltage", "3.75"), ("RSSI", "-54")][..],
            json!(23),
            Value::Null,
            json!(-54),
        ),
        // Between two points on the curve...
        (&[("Battery-Voltage", "4.06")], json!(81), Value::Null, Value::Null),
        (&[("Battery-Voltage", "2.90")], json!(0), Value::Null, Value::Null),
        (&[("Battery-Voltage", "4.30")], json!(100), Value::Null, Value::Null),
        // A device that measures its own charge knows better...
        (
            &[
                ("Battery-Voltage", "3.75"),
                ("Percent-Charged", "64"),
                ("Battery-Charging", "1"),
            ],
            json!(64),
            json!(true),
            Value::Null,
        ),
        // ...unless the measurement failed.
        (
            &[
                ("Battery-Voltage", "3.75"),
                ("Percent-Charged", "-1"),
                ("Battery-Charging", "0"),
            ],
            json!(23),
            json!(false),
            Value::Null,
        ),
        (
            &[("Battery-Voltage", "0.00"), ("RSSI", "0")],
            Value::Null,
            Value::Null,
            Value::Null,
        ),
        (&[], Value::Null, Value::Null, Value::Null),
    ] {
        let mut request = app
            .get("/api/display")
            .header("ID", MAC)
            .header("Access-Token", setup["api_key"].as_str().unwrap())
            .header("FW-Version", "1.8.22");
        for (name, value) in headers {
            request = request.header(name, value);
        }
        request.await.assert_ok();

        app.get("/")
            .await
            .assert_inertia()
            .equals("devices.0.battery_percent", percent)
            .equals("devices.0.is_charging", charging)
            .equals("devices.0.wifi_signal", signal)
            .equals("devices.0.firmware_version", "1.8.22");
    }
}
