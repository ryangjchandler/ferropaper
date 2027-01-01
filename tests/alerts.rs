mod common;

use app::alerts::{CurrentScreen, DeviceOffline, LowBattery};
use laravel::http::{Method, client};
use laravel::notification::{self, SentNotification};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

use common::owner;

const MAC: &str = "A4:CF:12:9B:03:7E";
const OWNER: &str = "ferris@example.com";

fn with_an_address() -> Application {
    app::testing::configure().with_env("ALERT_EMAIL", OWNER).create()
}

fn with_a_topic() -> Application {
    app::testing::configure()
        .with_envs([
            ("ALERT_EMAIL", ""),
            ("APP_URL", "https://ferropaper.test/"),
            ("NTFY_TOPIC", "screens"),
            ("NTFY_URL", "http://ntfy.test"),
        ])
        .create()
}

fn is_to_owner<T>(sent: &SentNotification<T>) -> bool {
    sent.mail()
        .is_some_and(|mail| mail.to().iter().any(|to| to.email() == OWNER))
}

async fn set_up(app: &Application) -> Value {
    app.travel_to("2026-07-01T12:00:00Z".parse::<Timestamp>().unwrap());

    app.get("/api/setup").header("ID", MAC).await.assert_ok().json()
}

/// Check in with these headers as well as the usual ones.
async fn check_in(app: &Application, setup: &Value, headers: &[(&'static str, &str)]) -> Value {
    let mut request = app
        .get("/api/display")
        .header("ID", MAC)
        .header("Access-Token", setup["api_key"].as_str().unwrap())
        .header("Model", "og");
    for (name, value) in headers {
        request = request.header(name, *value);
    }

    let answer = request.await.assert_ok().json();
    send_alerts().await;

    answer
}

async fn report_offline(app: &Application) -> laravel::Result<()> {
    app.tick("report-offline").await?;
    send_alerts().await;

    Ok(())
}

/// Let alerts go out, because nothing waits for them. Each test has one thread, which they share.
async fn send_alerts() {
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
}

async fn choose(app: &Application, setup: &Value, field: &str, value: &str) {
    app.put(format!("/devices/{}/settings", setup["friendly_id"].as_str().unwrap()))
        .acting_as(&owner().await)
        .from("/")
        .form([(field, value)])
        .await
        .assert_redirect_back_without_errors();
}

#[laravel::test(app = with_an_address)]
async fn a_low_battery_is_reported_less_and_less_often(app: Application) {
    let alerts = notification::fake();
    let setup = set_up(&app).await;

    // Whether each check-in, this many hours after the last, sends an email...
    let mut sent = 0;
    for (hours, percent, emails) in [
        (0, "15", false),
        (1, "14", true),
        (23, "14", false),
        (1, "13", true),
        (47, "12", false),
        (1, "12", true),
        // Charging a little doesn't start over, but charging properly does...
        (1, "49", false),
        (1, "10", false),
        (1, "50", false),
        (1, "10", true),
        (23, "10", false),
        (1, "10", true),
    ] {
        app.travel(hours.hours());
        check_in(&app, &setup, &[("Percent-Charged", percent)]).await;

        sent += usize::from(emails);
        alerts.assert_sent_times::<LowBattery>(sent);
    }
    alerts.assert_sent_where::<LowBattery>(is_to_owner);

    // Nothing is due while it charges or once it's turned off...
    app.travel(30.days());
    check_in(&app, &setup, &[("Percent-Charged", "10"), ("Battery-Charging", "1")]).await;
    choose(&app, &setup, "emails_low_battery", "false").await;
    check_in(&app, &setup, &[("Percent-Charged", "10")]).await;
    alerts.assert_sent_times::<LowBattery>(sent);
}

#[laravel::test(app = with_an_address)]
async fn a_missing_device_is_reported_once_until_it_comes_back(app: Application) -> laravel::Result<()> {
    let alerts = notification::fake();
    let setup = set_up(&app).await;
    check_in(&app, &setup, &[]).await;

    // It's due after five minutes, and this is off until someone asks for it...
    app.travel(25.hours());
    report_offline(&app).await?;
    alerts.assert_sent_times::<DeviceOffline>(0);
    choose(&app, &setup, "emails_when_offline", "true").await;
    report_offline(&app).await?;
    report_offline(&app).await?;
    alerts.assert_sent_times::<DeviceOffline>(1);
    alerts.assert_sent_where::<DeviceOffline>(|sent| {
        let html = sent.mail().and_then(|mail| mail.html()).unwrap_or_default();

        is_to_owner(sent) && html.contains("1 July at 12:00") && html.contains("cid:logo")
    });

    check_in(&app, &setup, &[]).await;
    app.travel(24.hours());
    report_offline(&app).await?;
    alerts.assert_sent_times::<DeviceOffline>(1);
    app.travel(6.minutes());
    report_offline(&app).await?;
    alerts.assert_sent_times::<DeviceOffline>(2);

    Ok(())
}

#[laravel::test(app = with_an_address)]
async fn the_button_can_send_the_screen(app: Application) {
    let alerts = notification::fake();
    let setup = set_up(&app).await;
    choose(&app, &setup, "special_function", "send_to_me").await;
    // A device that hangs sideways is sent a landscape image, but people read it in portrait...
    choose(&app, &setup, "rotation", "90").await;
    let shown = check_in(&app, &setup, &[]).await;

    let answer = check_in(
        &app,
        &setup,
        &[
            ("special_function", "true"),
            ("Update-Source", "button"),
            ("Refresh-Rate", "900"),
        ],
    )
    .await;

    // The firmware goes back to its screen only if there's nothing else in the answer.
    assert_eq!(answer, json!({ "status": 0, "action": "send_to_me" }));
    alerts.assert_sent_where::<CurrentScreen>(|sent| {
        let png = &sent.notification().screen;
        let size = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());

        is_to_owner(sent) && (size(16), size(20)) == (480, 800)
    });
    assert_eq!(check_in(&app, &setup, &[]).await["filename"], shown["filename"]);
}

#[laravel::test(app = with_a_topic)]
async fn alerts_can_go_to_ntfy(app: Application) {
    let http = client::fake();
    let setup = set_up(&app).await;
    choose(&app, &setup, "special_function", "send_to_me").await;

    // The device's own address is for its network, so the link doesn't use it...
    check_in(
        &app,
        &setup,
        &[("Percent-Charged", "10"), ("Host", "192.168.1.20:8000")],
    )
    .await;
    check_in(&app, &setup, &[("special_function", "true")]).await;

    let sent = http.sent();
    assert_eq!(sent.len(), 2);
    let id = setup["friendly_id"].as_str().unwrap();
    assert_eq!(sent[0].data()["topic"], "screens");
    assert_eq!(sent[0].data()["title"], format!("{id} needs charging"));
    assert_eq!(
        sent[0].data()["click"],
        format!("https://ferropaper.test/devices/{id}/settings")
    );
    assert_eq!(sent[1].method(), Method::PUT);
    assert!(sent[1].url().starts_with("http://ntfy.test/screens?"));
    assert!(sent[1].body().starts_with(b"\x89PNG"));
}

fn without_an_address() -> Application {
    app::testing::configure()
        .with_envs([("ALERT_EMAIL", ""), ("NTFY_TOPIC", "")])
        .create()
}

#[laravel::test(app = without_an_address)]
async fn nothing_is_sent_without_an_address_or_topic(app: Application) -> laravel::Result<()> {
    let alerts = notification::fake();
    let setup = set_up(&app).await;
    choose(&app, &setup, "emails_when_offline", "true").await;
    choose(&app, &setup, "special_function", "send_to_me").await;

    check_in(&app, &setup, &[("Percent-Charged", "5")]).await;
    check_in(&app, &setup, &[("special_function", "true")]).await;
    app.travel(3.days());
    report_offline(&app).await?;
    alerts.assert_nothing_sent();

    Ok(())
}
