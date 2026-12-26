use app::models::Device;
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

#[laravel::test]
async fn the_home_page_shows_what_each_device_was_sent(app: Application) {
    app.travel_to("2026-07-01T17:30:20Z".parse::<Timestamp>().unwrap());

    let setup = set_up(&app, MAC).await;
    let home = app.get("/").await;

    home.assert_inertia()
        .component("Devices/Index")
        .equals("devices.0.friendly_id", &setup["friendly_id"])
        .equals("devices.0.last_screen_url", Value::Null)
        .equals("devices.0.seconds_since_seen", Value::Null);

    app.get("/api/display")
        .header("ID", MAC)
        .header("Access-Token", setup["api_key"].as_str().unwrap())
        .header("Model", "x")
        .header("Width", "1872")
        .header("Height", "1404")
        .await
        .assert_ok();
    app.travel(5.minutes());

    let home = app.get("/").await;

    home.assert_inertia()
        .equals("devices.0.last_screen_url", "/api/screens/1782927000")
        .equals("screen.next_url", "/api/screens/1782927300")
        .equals("devices.0.seconds_since_seen", 300)
        .equals("devices.0.model", "x")
        .equals("devices.0.width", 1872)
        .equals("devices.0.height", 1404);

    // Either one lets a visitor act as the device...
    assert!(!home.text().contains(MAC));
    assert!(!home.text().contains(setup["api_key"].as_str().unwrap()));
}

fn with_test_card() -> Application {
    app::testing::configure().with_env("DISPLAY_TEST_CARD", "true").create()
}

#[laravel::test(app = with_test_card)]
async fn the_test_card_replaces_the_clock(app: Application) {
    let setup = set_up(&app, MAC).await;
    let display: Value = app
        .get("/api/display")
        .header("ID", MAC)
        .header("Access-Token", setup["api_key"].as_str().unwrap())
        .await
        .assert_ok()
        .json();

    let image = app.get(display["image_url"].as_str().unwrap()).await;

    image.assert_ok().assert_header("content-type", "image/png");
    assert!(image.bytes().len() <= 90_000);

    app.get("/")
        .await
        .assert_inertia()
        .equals("devices.0.last_screen_url", "/api/screens/test-card")
        .equals("screen.next_url", "/api/screens/test-card");
}
