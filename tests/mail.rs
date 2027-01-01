use app::mail::{CurrentScreen, DeviceOffline, LowBattery};
use laravel::mail;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

const MAC: &str = "A4:CF:12:9B:03:7E";
const OWNER: &str = "ferris@example.com";

fn with_an_address() -> Application {
    app::testing::configure().with_env("ALERT_EMAIL", OWNER).create()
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

    request.await.assert_ok().json()
}

async fn choose(app: &Application, setup: &Value, field: &str, value: &str) {
    app.put(format!("/devices/{}/settings", setup["friendly_id"].as_str().unwrap()))
        .from("/")
        .form([(field, value)])
        .await
        .assert_redirect_back_without_errors();
}

#[laravel::test(app = with_an_address)]
async fn a_low_battery_is_emailed_less_and_less_often(app: Application) {
    let mail = mail::fake();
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
        mail.assert_sent_times::<LowBattery>(sent);
    }
    mail.assert_sent_to::<LowBattery>(OWNER);

    // Nothing is due while it charges or once it's turned off...
    app.travel(30.days());
    check_in(&app, &setup, &[("Percent-Charged", "10"), ("Battery-Charging", "1")]).await;
    choose(&app, &setup, "emails_low_battery", "false").await;
    check_in(&app, &setup, &[("Percent-Charged", "10")]).await;
    mail.assert_sent_times::<LowBattery>(sent);
}

#[laravel::test(app = with_an_address)]
async fn a_missing_device_is_emailed_once_until_it_comes_back(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let setup = set_up(&app).await;
    check_in(&app, &setup, &[]).await;

    // It's due after five minutes, and this is off until someone asks for it...
    app.travel(25.hours());
    app.tick("report-offline").await?;
    mail.assert_sent_times::<DeviceOffline>(0);
    choose(&app, &setup, "emails_when_offline", "true").await;
    app.tick("report-offline").await?;
    app.tick("report-offline").await?;
    mail.assert_sent_times::<DeviceOffline>(1);
    mail.assert_sent_where::<DeviceOffline>(|sent| {
        sent.has_to(OWNER)
            && sent
                .html()
                .is_some_and(|html| html.contains("1 July at 12:00") && html.contains("cid:logo"))
    });

    check_in(&app, &setup, &[]).await;
    app.travel(24.hours());
    app.tick("report-offline").await?;
    mail.assert_sent_times::<DeviceOffline>(1);
    app.travel(6.minutes());
    app.tick("report-offline").await?;
    mail.assert_sent_times::<DeviceOffline>(2);

    Ok(())
}

#[laravel::test(app = with_an_address)]
async fn the_button_can_email_the_screen(app: Application) {
    let mail = mail::fake();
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
    mail.assert_sent_where::<CurrentScreen>(|sent| {
        let png = &sent.mailable().screen;
        let size = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());

        sent.has_to(OWNER) && (size(16), size(20)) == (480, 800)
    });
    assert_eq!(check_in(&app, &setup, &[]).await["filename"], shown["filename"]);
}

fn without_an_address() -> Application {
    app::testing::configure().with_env("ALERT_EMAIL", "").create()
}

#[laravel::test(app = without_an_address)]
async fn nothing_is_emailed_without_an_address(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let setup = set_up(&app).await;
    choose(&app, &setup, "emails_when_offline", "true").await;
    choose(&app, &setup, "special_function", "send_to_me").await;

    check_in(&app, &setup, &[("Percent-Charged", "5")]).await;
    check_in(&app, &setup, &[("special_function", "true")]).await;
    app.travel(3.days());
    app.tick("report-offline").await?;
    mail.assert_nothing_sent();

    Ok(())
}
