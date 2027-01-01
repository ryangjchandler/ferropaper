mod common;

use app::models::{InstalledPlugin, Slot};
use app::plugins::{self, Drawing};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

use common::owner;

/// A device and its playlist, which starts with the clock.
struct Tester {
    app: Application,
    mac: &'static str,
    setup: Value,
}

impl Tester {
    async fn new(app: &Application, mac: &'static str) -> Self {
        let setup = app.get("/api/setup").header("ID", mac).await.assert_ok().json();

        Self {
            app: app.clone(),
            mac,
            setup,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("/devices/{}/{path}", self.setup["friendly_id"].as_str().unwrap())
    }

    async fn check_in(&self) -> Value {
        self.app
            .get("/api/display")
            .header("ID", self.mac)
            .header("Access-Token", self.setup["api_key"].as_str().unwrap())
            .await
            .assert_ok()
            .json()
    }

    /// Check in, and say which item was sent.
    async fn next(&self) -> Option<u64> {
        self.check_in().await;

        self.items()
            .await
            .iter()
            .filter(|item| item["seconds_since_shown"] == 0)
            .map(|item| item["id"].as_u64().unwrap())
            .next()
    }

    async fn page(&self, query: &str) -> TestResponse {
        let page = self
            .app
            .get(self.url(&format!("playlist{query}")))
            .acting_as(&owner().await)
            .await;
        page.assert_ok();

        page
    }

    async fn items(&self) -> Vec<Value> {
        self.page("")
            .await
            .assert_inertia()
            .prop("items")
            .unwrap()
            .as_array()
            .unwrap()
            .clone()
    }

    async fn add(&self, plugin: &str) -> u64 {
        self.app
            .post(self.url("playlist-items"))
            .acting_as(&owner().await)
            .from("/")
            .form([("layout", "full"), ("slots[0][plugin]", plugin)])
            .await
            .assert_redirect_to(self.url("playlist"));

        self.items().await.last().unwrap()["id"].as_u64().unwrap()
    }

    /// What each part of a screen has, as the builder edits it.
    async fn slots(&self, item: u64) -> Value {
        let builder = self
            .app
            .get(self.url(&format!("playlist-items/{item}/edit")))
            .acting_as(&owner().await)
            .await;

        builder.assert_ok().assert_inertia().prop("item.slots").unwrap().clone()
    }

    async fn put(&self, path: &str, form: &[(&str, &str)]) -> TestResponse {
        self.app
            .put(self.url(path))
            .acting_as(&owner().await)
            .from("/")
            .form(form.to_vec())
            .await
    }
}

const MAC: &str = "A4:CF:12:9B:03:7E";

fn at(app: &Application, time: &str) {
    app.travel_to(time.parse::<Timestamp>().unwrap());
}

#[laravel::test]
async fn a_playlist_moves_on_at_each_check_in(app: Application) {
    at(&app, "2026-07-01T12:00:00Z");
    let device = Tester::new(&app, MAC).await;
    let clock = device.items().await[0]["id"].as_u64().unwrap();
    assert_eq!(device.next().await, Some(clock));

    let card = device.add("test-card").await;
    let again = device.add("clock").await;
    device
        .put(&format!("playlist-items/{card}/schedule"), &[("duration", "3600")])
        .await
        .assert_redirect_back_without_errors();

    for (item, refresh_rate) in [(card, 3600), (again, 300), (clock, 300), (card, 3600)] {
        app.travel(1.minutes());
        assert_eq!(device.check_in().await["refresh_rate"], refresh_rate);
        assert_eq!(
            device
                .items()
                .await
                .iter()
                .position(|i| i["is_last_shown"] == true)
                .map(|i| [clock, card, again][i]),
            Some(item)
        );
    }

    // A new item goes first, then the rotation carries on below it...
    device
        .put(&format!("playlist-items/{again}/position"), &[("position", "1")])
        .await;
    let first = device.add("test-card").await;
    device
        .put(&format!("playlist-items/{first}/position"), &[("position", "2")])
        .await;
    // The order is now again, first, clock, card.
    for item in [first, clock, card, again] {
        app.travel(1.minutes());
        assert_eq!(device.next().await, Some(item));
    }

    device
        .put(&format!("playlist-items/{first}/visibility"), &[("is_hidden", "true")])
        .await;
    app.delete(device.url(&format!("playlist-items/{clock}")))
        .acting_as(&owner().await)
        .from("/")
        .await;
    app.travel(1.minutes());
    assert_eq!(device.next().await, Some(card));
}

#[laravel::test]
async fn items_belong_to_one_device(app: Application) {
    let device = Tester::new(&app, MAC).await;
    let other = Tester::new(&app, "A4:CF:12:9B:03:7F").await;
    let item = other.items().await[0]["id"].as_u64().unwrap();

    app.delete(device.url(&format!("playlist-items/{item}")))
        .acting_as(&owner().await)
        .await
        .assert_not_found();
    assert_eq!(other.items().await.len(), 1);

    device.add("test-card").await;
    app.post(device.url("playlist/copies"))
        .acting_as(&owner().await)
        .from("/")
        .form([("to", other.setup["friendly_id"].as_str().unwrap())])
        .await
        .assert_redirect_back_without_errors();
    assert_eq!(other.items().await.len(), 3);
    assert_eq!(device.items().await.len(), 2);
}

fn in_london() -> Application {
    app::testing::configure()
        .with_env("DISPLAY_TIMEZONE", "Europe/London")
        .create()
}

#[laravel::test(app = in_london)]
async fn items_keep_to_their_schedules(app: Application) {
    let device = Tester::new(&app, MAC).await;
    let clock = device.items().await[0]["id"].as_u64().unwrap();
    let card = device.add("test-card").await;
    let schedule = format!("playlist-items/{card}/schedule");
    let only = format!("playlist-items/{clock}/visibility");
    device.put(&only, &[("is_hidden", "true")]).await;

    // Friday and Saturday nights in London, where it's an hour ahead of UTC in July...
    let nights = [
        ("is_scheduled", "true"),
        ("days[]", "5"),
        ("days[]", "6"),
        ("hours[0][from]", "22:00"),
        ("hours[0][until]", "02:00"),
        ("hours[1][from]", "12:00"),
        ("hours[1][until]", "13:00"),
    ];
    device
        .put(&schedule, &nights)
        .await
        .assert_redirect_back_without_errors();
    for (time, is_shown) in [
        ("2026-07-02T21:30:00Z", false),
        ("2026-07-03T00:30:00Z", false),
        ("2026-07-03T11:00:00Z", true),
        ("2026-07-03T12:00:00Z", false),
        ("2026-07-03T20:59:59Z", false),
        ("2026-07-03T21:00:00Z", true),
        ("2026-07-04T00:59:00Z", true),
        ("2026-07-04T01:00:00Z", false),
        ("2026-07-05T00:30:00Z", true),
        ("2026-07-05T21:30:00Z", false),
    ] {
        at(&app, time);
        assert_eq!(device.next().await.is_some(), is_shown, "at {time}");
    }

    // Dates that come back every year can run past New Year...
    let mut winter = vec![
        ("is_scheduled", "true"),
        ("hours[0][from]", "00:00"),
        ("hours[0][until]", "00:00"),
    ];
    winter.extend(["1", "2", "3", "4", "5", "6", "7"].map(|day| ("days[]", day)));
    winter.extend([
        ("first_date", "2024-12-20"),
        ("last_date", "2024-01-02"),
        ("every_year", "true"),
    ]);
    device
        .put(&schedule, &winter)
        .await
        .assert_redirect_back_without_errors();
    for (time, is_shown) in [
        ("2026-12-19T23:59:00Z", false),
        ("2026-12-20T00:00:00Z", true),
        ("2027-01-02T23:59:00Z", true),
        ("2027-01-03T00:00:00Z", false),
    ] {
        at(&app, time);
        assert_eq!(device.next().await.is_some(), is_shown, "at {time}");
    }

    for (form, field) in [
        (
            vec![
                ("is_scheduled", "true"),
                ("hours[0][from]", "09:00"),
                ("hours[0][until]", "10:00"),
            ],
            "days",
        ),
        (vec![("is_scheduled", "true"), ("days[]", "1")], "hours"),
        (vec![("duration", "299")], "duration"),
        (
            vec![
                ("is_scheduled", "true"),
                ("days[]", "1"),
                ("hours[0][from]", "09:00"),
                ("hours[0][until]", "10:00"),
                ("first_date", "2026-07-02"),
                ("last_date", "2026-07-01"),
            ],
            "last_date",
        ),
    ] {
        device
            .put(&schedule, &form)
            .await
            .assert_redirect_back_with_errors(&[field]);
    }
}

#[laravel::test]
async fn important_items_show_alone_during_their_schedule(app: Application) {
    at(&app, "2026-07-01T08:00:00Z");
    let device = Tester::new(&app, MAC).await;
    let clock = device.items().await[0]["id"].as_u64().unwrap();
    let card = device.add("test-card").await;
    let form = [
        ("is_scheduled", "true"),
        ("days[]", "3"),
        ("hours[0][from]", "09:00"),
        ("hours[0][until]", "10:00"),
        ("is_important", "true"),
    ];
    device.put(&format!("playlist-items/{card}/schedule"), &form).await;

    for (time, item) in [
        ("2026-07-01T08:59:00Z", clock),
        ("2026-07-01T09:00:00Z", card),
        ("2026-07-01T09:30:00Z", card),
        ("2026-07-01T10:00:00Z", clock),
        ("2026-07-02T09:30:00Z", clock),
    ] {
        at(&app, time);
        assert_eq!(device.next().await, Some(item), "at {time}");
    }

    // The page says why, now or at another time...
    device
        .page("?at=2026-07-01T09:30")
        .await
        .assert_inertia()
        .equals("items.0.absence", "important_active")
        .equals("items.1.absence", Value::Null)
        .equals("upcoming.0", json!({ "time": "09:30", "item_id": card }))
        .equals("upcoming.6", json!({ "time": "10:00", "item_id": clock }));
    device
        .page("")
        .await
        .assert_inertia()
        .equals("items.1.absence", "out_of_schedule")
        .equals("gap", Value::Null);

    device
        .put(&format!("playlist-items/{clock}/visibility"), &[("is_hidden", "true")])
        .await;
    device
        .page("?at=2026-07-08T09:30")
        .await
        .assert_inertia()
        .equals("gap", "Wednesday at 10:00");
}

#[laravel::test]
async fn a_screen_that_stays_the_same_goes_stale(app: Application) {
    at(&app, "2026-07-01T08:00:00Z");
    let device = Tester::new(&app, MAC).await;
    let clock = device.items().await[0]["id"].as_u64().unwrap();
    let card = device.add("test-card").await;
    device.put("smart-skip", &[("stale_after_days", "1")]).await;

    let mut shown = Vec::new();
    for _ in 0..5 {
        shown.push(device.next().await.unwrap());
        app.travel(12.hours());
    }

    // The card is a day old at its third turn, while the clock keeps changing...
    assert_eq!(shown, [clock, card, clock, clock, clock]);
    assert_eq!(device.items().await[1]["is_stale"], true);

    device
        .put("smart-skip", &[])
        .await
        .assert_redirect_back_without_errors();
    assert_eq!(device.next().await, Some(card));
}

#[laravel::test]
async fn items_that_cannot_draw_are_passed_over(app: Application) {
    at(&app, "2026-07-01T08:00:00Z");
    let _http = client::fake().with("*", 503);
    let device = Tester::new(&app, MAC).await;
    let clock = device.items().await[0]["id"].as_u64().unwrap();
    device.add("weather").await;
    app.put("/plugins/weather/approval")
        .acting_as(&owner().await)
        .from("/")
        .form([("request", r#"{"hosts":["api.open-meteo.com"],"secrets":{}}"#)])
        .await;

    assert_eq!(device.next().await, Some(clock));
    app.travel(1.minutes());
    assert_eq!(device.next().await, Some(clock));
    assert!(device.page("").await.text().contains("status 503"));
    app.get(device.url("timeline"))
        .acting_as(&owner().await)
        .await
        .assert_inertia()
        .equals("check_ins.0.screen", "Clock")
        .equals("check_ins.0.passed_over.0.screen", "Weather")
        .equals("newer", Value::Null);
    app.get(device.url("logs?source=plugin"))
        .acting_as(&owner().await)
        .await
        .assert_inertia()
        .equals("entries.0.details.plugin", "weather");

    // With nothing else to show, the last screen stays...
    let filename = device.check_in().await["filename"].clone();
    device
        .put(&format!("playlist-items/{clock}/visibility"), &[("is_hidden", "true")])
        .await;
    app.travel(1.minutes());
    assert_eq!(device.check_in().await["filename"], filename);
}

#[laravel::test]
async fn a_screen_can_be_split_between_plugins(app: Application) {
    let http = client::fake().with("*", 503);
    let device = Tester::new(&app, MAC).await;
    device.next().await;

    app.post(device.url("playlist-items"))
        .acting_as(&owner().await)
        .from("/")
        .form([
            ("layout", "1Lx2R"),
            ("slots[0][plugin]", "clock"),
            ("slots[1][plugin]", "weather"),
            ("slots[2][plugin]", "weather"),
        ])
        .await
        .assert_redirect_to(device.url("playlist"));
    let item = device.items().await[1]["id"].as_u64().unwrap();

    // Each place has its own settings...
    device
        .put(
            &format!("playlist-items/{item}"),
            &[
                ("name", "Travel"),
                ("layout", "1Lx2R"),
                ("slots[0][plugin]", "clock"),
                ("slots[0][settings][clock]", "24"),
                ("slots[1][plugin]", "weather"),
                ("slots[1][settings][place]", "Lima"),
                ("slots[1][settings][latitude]", "-12"),
                ("slots[1][settings][longitude]", "-77"),
                ("slots[2][plugin]", "weather"),
                ("slots[2][settings][place]", "Oslo"),
                ("slots[2][settings][latitude]", "60"),
                ("slots[2][settings][longitude]", "11"),
            ],
        )
        .await
        .assert_redirect_back_without_errors();
    device.page("").await.assert_inertia().equals("items.1.name", "Travel");
    let slots = device.slots(item).await;
    assert_eq!(slots[1]["settings"]["place"], "Lima");
    assert_eq!(slots[2]["settings"]["place"], "Oslo");
    http.assert_nothing_sent();

    // ...and the parts that work are shown.
    app.get(device.url(&format!("playlist-items/{item}/preview")))
        .acting_as(&owner().await)
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    app.travel(1.minutes());
    assert_eq!(device.next().await, Some(item));

    device
        .put(
            &format!("playlist-items/{item}"),
            &[
                ("layout", "1Lx1R"),
                ("slots[0][plugin]", "clock"),
                ("slots[1][plugin]", "weather"),
                ("slots[1][settings][latitude]", "91"),
            ],
        )
        .await
        .assert_redirect_back_with_errors(&["slots.1.settings.latitude"]);
    app.post(device.url("playlist-items"))
        .acting_as(&owner().await)
        .from("/")
        .form([("layout", "2x2"), ("slots[0][plugin]", "clock")])
        .await
        .assert_redirect_back_with_errors(&["slots"]);
    assert_eq!(device.slots(item).await, slots);
}

impl Tester {
    /// Check in as an OG whose button did `function`, or as one that woke by itself.
    async fn press(&self, function: Option<&str>) -> Value {
        let request = self
            .app
            .get("/api/display")
            .header("ID", self.mac)
            .header("Access-Token", self.setup["api_key"].as_str().unwrap())
            .header("Model", "og")
            .header("Refresh-Rate", "900");

        match function {
            Some(function) => request
                .header("Update-Source", "button")
                .header("special_function", function),
            None => request.header("Update-Source", "timer"),
        }
        .await
        .assert_ok()
        .json()
    }

    async fn click(&self) -> Value {
        self.app
            .get("/api/display")
            .header("ID", self.mac)
            .header("Access-Token", self.setup["api_key"].as_str().unwrap())
            .header("Update-Source", "button")
            .await
            .assert_ok()
            .json()
    }

    async fn choose(&self, field: &str, value: &str) {
        self.put("settings", &[(field, value)])
            .await
            .assert_redirect_back_without_errors();
    }

    /// What the last check-in was sent, by name.
    async fn sent(&self) -> String {
        self.app
            .get(self.url("timeline"))
            .acting_as(&owner().await)
            .await
            .assert_inertia()
            .prop("check_ins.0.screen")
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    }
}

#[laravel::test]
async fn the_button_runs_the_action_it_was_assigned(app: Application) {
    at(&app, "2026-07-01T12:00:00Z");
    let device = Tester::new(&app, MAC).await;
    device.add("test-card").await;
    device.press(None).await;
    app.travel(5.minutes());
    device.press(None).await;
    assert_eq!(device.sent().await, "Test card");

    // The firmware draws nothing unless the action matches, and forgets the function unless it's repeated...
    device.choose("special_function", "rewind").await;
    app.travel(5.minutes());
    assert_eq!(device.press(None).await["special_function"], "rewind");
    assert_eq!(device.sent().await, "Clock");
    app.travel(1.minutes());
    assert_eq!(device.press(Some("true")).await["action"], "guest_mode");
    assert_eq!(device.sent().await, "Test card");

    device.choose("special_function", "restart_playlist").await;
    app.travel(1.minutes());
    device.press(None).await;
    app.travel(1.minutes());
    device.press(None).await;
    assert_eq!(device.sent().await, "Test card");
    app.travel(1.minutes());
    assert_eq!(device.press(Some("true")).await["action"], "restart_playlist");
    assert_eq!(device.sent().await, "Clock");
    // The firmware keeps the refresh rate it had...
    app.get("/")
        .acting_as(&owner().await)
        .await
        .assert_inertia()
        .equals("devices.0.next_check_in", "12:29");

    device.choose("special_function", "identify").await;
    let id = device.press(Some("true")).await;
    assert_eq!(id["action"], "identify");
    assert_eq!(device.sent().await, device.setup["friendly_id"].as_str().unwrap());

    // An X names the function instead. Sleeping keeps the screen that's already there...
    let asleep = device.press(Some("sleep")).await;
    assert_eq!(asleep["action"], "sleep");
    assert_eq!(asleep["refresh_rate"], 8 * 60 * 60);
    assert_eq!(asleep["filename"], id["filename"]);
}

#[laravel::test]
async fn the_button_turns_pages(app: Application) {
    at(&app, "2026-07-01T12:00:00Z");
    let device = Tester::new(&app, MAC).await;
    // The clock has no pages, `long` needs three for its items, and `photos` says it has two.
    install(
        "demo/long",
        "export default definePlugin({ render: () => <List more>{Array.from({ length: 30 }, (_, i) => <Text>Item {i + 1}</Text>)}</List> });",
    )
    .await;
    install(
        "demo/photos",
        "export default definePlugin({ render: () => <Text size=\"display\">{pages(2)}</Text> });",
    )
    .await;
    device.choose("special_function", "next_page").await;

    // The firmware only remembers names it knows...
    assert_eq!(device.press(None).await["special_function"], "guest_mode");
    let clock = device.press(Some("true")).await;
    assert_eq!(clock["action"], "guest_mode");
    assert_eq!(device.sent().await, "Clock");

    app.post(device.url("playlist-items"))
        .acting_as(&owner().await)
        .from("/")
        .form([
            ("layout", "1Lx1R"),
            ("slots[0][plugin]", "demo/photos"),
            ("slots[1][plugin]", "demo/long"),
        ])
        .await
        .assert_redirect_to(device.url("playlist"));
    let mut images = Vec::new();
    for screen in [
        "demo/photos, demo/long",
        "demo/photos, demo/long, page 2",
        "demo/photos, demo/long, page 3",
        "demo/photos, demo/long",
    ] {
        app.travel(1.minutes());
        // After the last page comes the first again.
        let press = if images.is_empty() { None } else { Some("true") };
        images.push(device.press(press).await["filename"].clone());
        assert_eq!(device.sent().await, screen);
    }
    assert!(images[0] != images[1] && images[1] != images[2]);

    // Nothing is missed or repeated between one page and the next.
    let mut items = Vec::new();
    for page in 1..=3 {
        let drawn = plugins::render(&Slot::new("demo/long".to_owned()), (400, 480), page, false)
            .await
            .unwrap();
        assert!(drawn.has_page);
        let Ok(Drawing::Elements(elements)) = drawn.drawing else {
            panic!("page {page} should have something on it");
        };
        items.extend(
            elements
                .split("Item ")
                .skip(1)
                .map(|item| item.split('<').next().unwrap().parse::<u32>().unwrap()),
        );
    }
    assert_eq!(items, (1..=30).collect::<Vec<_>>());

    // Moving on leaves the page behind.
    app.travel(1.minutes());
    device.press(Some("true")).await;
    app.travel(5.minutes());
    device.press(None).await;
    assert_eq!(device.sent().await, "Clock");
    app.travel(5.minutes());
    device.press(None).await;
    assert_eq!(device.sent().await, "demo/photos, demo/long");
}

#[laravel::test]
async fn a_screen_can_repeat_until_the_button_is_pressed(app: Application) {
    at(&app, "2026-07-01T12:00:00Z");
    let device = Tester::new(&app, MAC).await;
    device.press(None).await;
    device.add("test-card").await;
    device.choose("special_function", "toggle_hold").await;

    device.press(Some("true")).await;
    assert_eq!(device.sent().await, "Clock");
    for _ in 0..2 {
        app.travel(5.minutes());
        device.press(None).await;
        assert_eq!(device.sent().await, "Clock");
    }

    app.travel(1.minutes());
    device.click().await;
    assert_eq!(device.sent().await, "Test card");
    app.travel(5.minutes());
    device.press(None).await;
    assert_eq!(device.sent().await, "Test card");

    app.travel(5.minutes());
    device.press(Some("true")).await;
    assert_eq!(device.sent().await, "Clock");
    app.travel(5.minutes());
    device.press(None).await;
    assert_eq!(device.sent().await, "Test card");
}

#[laravel::test]
async fn guests_only_see_the_screen_chosen_for_them(app: Application) {
    at(&app, "2026-07-01T12:00:00Z");
    let device = Tester::new(&app, MAC).await;
    let card = device.add("test-card").await;
    let other = Tester::new(&app, "A4:CF:12:9B:03:7F").await;
    let elsewhere = other.items().await[0]["id"].to_string();
    device
        .put("settings", &[("guest_item_id", &elsewhere)])
        .await
        .assert_redirect_back_with_errors(&["guest_item_id"]);

    device.choose("special_function", "guest_mode").await;
    device.press(Some("true")).await;
    assert_eq!(device.sent().await, device.setup["friendly_id"].as_str().unwrap());
    device.press(Some("true")).await;
    assert_ne!(device.sent().await, device.setup["friendly_id"].as_str().unwrap());

    device.choose("guest_item_id", &card.to_string()).await;
    device.choose("guest_minutes", "30").await;
    app.travel(1.minutes());
    let guest = device.press(Some("true")).await;
    assert_eq!(guest["action"], "guest_mode");
    assert_eq!(guest["refresh_rate"], 1800);

    // Pressing the button doesn't bring the rest back...
    app.travel(10.minutes());
    assert_eq!(device.click().await["refresh_rate"], 1200);
    assert_eq!(device.sent().await, "Test card");

    app.travel(20.minutes());
    device.press(None).await;
    app.travel(5.minutes());
    device.press(None).await;
    assert!(
        device
            .items()
            .await
            .iter()
            .all(|item| !item["seconds_since_shown"].is_null())
    );
}

#[laravel::test]
async fn sleep_and_low_battery_screens_leave_the_playlist_alone(app: Application) {
    at(&app, "2026-07-01T23:00:00Z");
    let device = Tester::new(&app, MAC).await;
    let read = async |voltage: &str| {
        app.get("/api/display")
            .header("ID", MAC)
            .header("Access-Token", device.setup["api_key"].as_str().unwrap())
            .header("Model", "og")
            .header("Battery-Voltage", voltage)
            .await
            .assert_ok();
        device.sent().await
    };

    assert_eq!(read("3.60").await, "Low battery");
    device.choose("shows_low_battery_screen", "false").await;
    assert_eq!(read("3.60").await, "Clock");
    device.choose("shows_low_battery_screen", "true").await;
    // 7% is the limit for an OG...
    assert_eq!(read("3.65").await, "Clock");

    device
        .put("quiet-hours", &[("quiet_from", "22:00"), ("quiet_until", "07:00")])
        .await;
    assert_eq!(read("4.00").await, "Clock");
    device.choose("shows_sleep_screen", "true").await;
    assert_eq!(device.press(None).await["refresh_rate"], 8 * 60 * 60);
    assert_eq!(device.sent().await, "Asleep");

    // Someone who presses the button at night wants to see something...
    device.click().await;
    assert_eq!(device.sent().await, "Clock");
}

#[laravel::test]
async fn a_lone_screen_waits_for_new_data(app: Application) {
    at(&app, "2026-07-01T12:00:00Z");
    let days = |value: Value| json!([value, value, value, value, value]);
    let _http = client::fake().with(
        "api.open-meteo.com/*",
        json!({
            "current": { "temperature_2m": 7.4, "apparent_temperature": 3.1, "weather_code": 2, "wind_speed_10m": 14.0 },
            "daily": {
                "time": ["2026-07-01", "2026-07-02", "2026-07-03", "2026-07-04", "2026-07-05"],
                "weather_code": days(json!(61)),
                "temperature_2m_max": days(json!(12.6)),
                "temperature_2m_min": days(json!(-6.8)),
                "precipitation_probability_max": days(json!(10)),
            },
        }),
    );
    app.put("/plugins/weather/approval")
        .acting_as(&owner().await)
        .from("/")
        .form([("request", r#"{"hosts":["api.open-meteo.com"],"secrets":{}}"#)])
        .await
        .assert_redirect_back_without_errors();
    let device = Tester::new(&app, MAC).await;
    let clock = device.items().await[0]["id"].as_u64().unwrap();
    // The clock doesn't fetch anything, so it could change at any time...
    assert_eq!(device.check_in().await["refresh_rate"], 300);

    let weather = device.add("weather").await;
    assert_eq!(device.check_in().await["refresh_rate"], 300);
    device
        .put(&format!("playlist-items/{clock}/visibility"), &[("is_hidden", "true")])
        .await;

    // The weather is fetched every 15 minutes...
    app.travel(5.minutes());
    assert_eq!(device.check_in().await["refresh_rate"], 600);
    assert_eq!(device.sent().await, "Weather");
    // ...which never shortens the wait that was chosen.
    device
        .put(&format!("playlist-items/{weather}/schedule"), &[("duration", "3600")])
        .await;
    assert_eq!(device.check_in().await["refresh_rate"], 3600);
    device
        .put(&format!("playlist-items/{weather}/schedule"), &[("duration", "300")])
        .await;
    device.choose("waits_for_update", "false").await;
    assert_eq!(device.check_in().await["refresh_rate"], 300);
}

#[laravel::test]
async fn a_mirror_can_see_the_current_screen(app: Application) {
    let device = Tester::new(&app, MAC).await;
    let key = device.setup["api_key"].as_str().unwrap();
    let current = async |key: &str| app.get("/api/display/current").header("Access-Token", key).await;

    assert_eq!(current(key).await.assert_ok().json()["status"], 404);
    let sent = device.check_in().await;
    assert_eq!(current(key).await.json()["filename"], sent["filename"]);
    current(&key.to_lowercase()).await.assert_status(401);

    app.delete(format!("/devices/{}", device.setup["friendly_id"].as_str().unwrap()))
        .acting_as(&owner().await)
        .await
        .assert_redirect_to("/");
    current(key).await.assert_status(401);
    app.assert_database_count("playlist_items", 0).await;
}

const SHOWS_WEBHOOK: &str = "export default definePlugin({
            webhook: 'data',
            render: (_: null, { webhook }: Screen) => {
                if (!webhook) skip('Nothing was sent yet');
                return <Text size={40}>{JSON.stringify(webhook)}</Text>;
            },
        });";

async fn install(name: &str, code: &str) {
    create!(InstalledPlugin {
        name: name,
        version: "1.0.0",
        commit: "0".repeat(40),
        sha256: app::plugins::sha256(code),
        filename: "plugin.tsx",
        code: code,
    })
    .await
    .unwrap();
}

#[laravel::test]
async fn other_software_can_send_data_to_a_screen(app: Application) {
    at(&app, "2026-07-01T12:00:00Z");
    install("someone/inbox", SHOWS_WEBHOOK).await;
    let device = Tester::new(&app, MAC).await;
    let item = device.add("someone/inbox").await;
    device.check_in().await;
    assert_eq!(device.sent().await, "Clock");

    let address = async |item: u64| {
        let slots = device.slots(item).await;
        let url = slots[0]["webhook_url"].as_str().unwrap();
        url[url.find("/api/").unwrap()..].to_owned()
    };
    let url = address(item).await;
    let push = async |body: Value| app.post(&url).json(body).await;
    let stored = async || app.get(&url).await.assert_ok().json()["merge_variables"].clone();

    push(json!({ "merge_variables": { "a": { "x": 1 }, "list": [1, 2] } }))
        .await
        .assert_ok();
    app.travel(5.minutes());
    device.check_in().await;
    assert_eq!(device.sent().await, "Someone/inbox".to_lowercase());

    push(json!({ "merge_variables": { "a": { "y": 2 }, "list": [3] }, "merge_strategy": "deep_merge" })).await;
    assert_eq!(stored().await, json!({ "a": { "x": 1, "y": 2 }, "list": [3] }));
    push(json!({ "merge_variables": { "list": [4, 5] }, "merge_strategy": "stream", "stream_limit": 2 })).await;
    assert_eq!(stored().await, json!({ "list": [4, 5] }));
    push(json!({ "merge_variables": { "list": [6] }, "merge_strategy": "stream" })).await;
    assert_eq!(stored().await, json!({ "list": [4, 5, 6] }));

    // A mistake keeps what was there...
    push(json!({ "merge_variables": [1] })).await.assert_status(422);
    push(json!({ "merge_variables": { "a": "x".repeat(200_000) } }))
        .await
        .assert_status(422);
    assert_eq!(stored().await, json!({ "list": [4, 5, 6] }));
    app.post("/api/webhooks/unknown")
        .json(json!({ "merge_variables": {} }))
        .await
        .assert_not_found();

    // A copy is there to show something else, and removing a screen forgets what it was sent...
    app.post(device.url(&format!("playlist-items/{item}/copies")))
        .acting_as(&owner().await)
        .from("/")
        .await;
    let copy = device.items().await[2]["id"].as_u64().unwrap();
    assert_ne!(address(copy).await, url);
    app.delete(device.url(&format!("playlist-items/{item}")))
        .acting_as(&owner().await)
        .from("/")
        .await;
    app.get(&url).await.assert_not_found();
    app.assert_database_count("webhooks", 0).await;
}

#[laravel::test]
async fn a_draft_is_drawn_without_saving_it(app: Application) {
    install("someone/inbox", SHOWS_WEBHOOK).await;
    let device = Tester::new(&app, MAC).await;
    let item = device.add("someone/inbox").await;
    let slot = device.slots(item).await[0].clone();
    let url = slot["webhook_url"].as_str().unwrap();
    app.post(&url[url.find("/api/").unwrap()..])
        .json(json!({ "merge_variables": { "a": 1 } }))
        .await
        .assert_ok();
    let before = device.items().await;
    let preview = async |device: &Tester, slots: Value| -> Value {
        app.post(device.url("screen-previews"))
            .acting_as(&owner().await)
            .json(json!({ "layout": "1Lx1R", "slots": slots, "look": { "shows_status_bar": true } }))
            .await
            .assert_ok()
            .json()
    };

    // What can't be used is drawn with its default, and a part can be empty...
    let clock = json!({ "plugin": "clock", "settings": { "clock": "25", "shows_date": true } });
    let drawn = preview(&device, json!([clock, { "plugin": null }])).await;
    assert!(drawn["image"].as_str().unwrap().starts_with("data:image/png;base64,"));
    assert_eq!(
        (&drawn["width"], &drawn["height"], &drawn["bar_height"]),
        (&json!(800), &json!(480), &json!(30))
    );
    assert_eq!(
        drawn["errors"],
        json!({ "slots.0.settings.clock": "Choose one of the options." })
    );
    let hidden = json!({ "layout": "full", "slots": [], "look": { "shows_status_bar": false } });
    let empty: Value = app
        .post(device.url("screen-previews"))
        .acting_as(&owner().await)
        .json(hidden)
        .await
        .json();
    assert_eq!(empty["image"], Value::Null);

    // It shows what was sent to its webhook, but not to another device's.
    let inbox = json!([{ "plugin": "someone/inbox", "key": slot["key"] }]);
    assert_eq!(
        preview(&device, inbox.clone()).await["problems"]["slots.0"],
        Value::Null
    );
    let other = Tester::new(&app, "A4:CF:12:9B:03:7F").await;
    assert_eq!(
        preview(&other, inbox).await["problems"]["slots.0"]["message"],
        "Nothing was sent yet"
    );

    assert_eq!(device.items().await, before);
}

#[laravel::test]
async fn a_webhook_keeps_its_address_when_its_screen_changes(app: Application) {
    install("someone/inbox", SHOWS_WEBHOOK).await;
    let device = Tester::new(&app, MAC).await;
    let item = device.add("someone/inbox").await;
    let slot = device.slots(item).await[0].clone();
    let key = slot["key"].as_str().unwrap();
    let save = async |device: &Tester, item: u64| {
        device
            .put(
                &format!("playlist-items/{item}"),
                &[
                    ("layout", "1Lx2R"),
                    ("slots[0][plugin]", "clock"),
                    ("slots[1][plugin]", "someone/inbox"),
                    ("slots[1][key]", key),
                    ("slots[2][plugin]", "someone/inbox"),
                    ("slots[2][key]", key),
                ],
            )
            .await
            .assert_redirect_back_without_errors();

        device.slots(item).await
    };

    // Two parts can't share it...
    let slots = save(&device, item).await;
    assert_eq!(slots[1]["webhook_url"], slot["webhook_url"]);
    assert_ne!(slots[2]["webhook_url"], slot["webhook_url"]);

    // ...and nor can another device.
    let other = Tester::new(&app, "A4:CF:12:9B:03:7F").await;
    let clock = other.items().await[0]["id"].as_u64().unwrap();
    let slots = save(&other, clock).await;
    assert_ne!(slots[1]["webhook_url"], slot["webhook_url"]);
}

#[laravel::test]
async fn data_can_be_fetched_again_before_it_is_due(app: Application) {
    at(&app, "2026-07-01T12:00:00Z");
    install(
        "someone/counter",
        "export default definePlugin({
            refresh: 3600,
            data: ({ previous }: any) => (previous ?? 0) + 1,
            render: (count: number) => <Text size={99}>{count}</Text>,
        });",
    )
    .await;
    let device = Tester::new(&app, MAC).await;
    let item = device.add("someone/counter").await;
    let preview = async || {
        app.get(device.url(&format!("playlist-items/{item}/preview")))
            .acting_as(&owner().await)
            .await
            .bytes()
            .to_vec()
    };

    let first = preview().await;
    assert!(preview().await == first);
    app.post(device.url(&format!("playlist-items/{item}/refreshes")))
        .acting_as(&owner().await)
        .from("/")
        .await
        .assert_redirect_back_without_errors();
    assert!(preview().await != first);
}

impl Tester {
    async fn post(&self, path: &str, form: &[(&str, &str)]) -> TestResponse {
        self.app
            .post(self.url(path))
            .acting_as(&owner().await)
            .from("/")
            .form(form.to_vec())
            .await
    }

    async fn saved(&self, name: &str) -> String {
        let page = self.page("").await;
        let saved = page.assert_inertia().prop("saved_playlists").unwrap().clone();

        saved
            .as_array()
            .unwrap()
            .iter()
            .find(|playlist| playlist["name"] == name)
            .unwrap_or_else(|| panic!("{name} should be saved"))["id"]
            .to_string()
    }

    async fn titles(&self) -> Vec<String> {
        self.items()
            .await
            .iter()
            .map(|item| item["slots"][0].as_str().unwrap().to_owned())
            .collect()
    }
}

#[laravel::test]
async fn saved_playlists_can_be_brought_back(app: Application) {
    at(&app, "2026-07-01T12:00:00Z");
    install("someone/inbox", SHOWS_WEBHOOK).await;
    let device = Tester::new(&app, MAC).await;
    let inbox = device.add("someone/inbox").await;
    device
        .put(&format!("playlist-items/{inbox}/schedule"), &[("duration", "3600")])
        .await;
    device.choose("guest_item_id", &inbox.to_string()).await;
    let url = device.slots(inbox).await[0]["webhook_url"].clone();
    let path = url.as_str().unwrap().split_once("/api/").unwrap().1.to_owned();
    let push = json!({ "merge_variables": { "a": 1 } });
    app.post(format!("/api/{path}")).json(push).await.assert_ok();
    device.post("saved-playlists", &[("name", "Day")]).await;

    // Another set of screens, which starts as a copy...
    device.post("saved-playlists", &[("name", "Night")]).await;
    for item in device.items().await {
        app.delete(device.url(&format!("playlist-items/{}", item["id"])))
            .acting_as(&owner().await)
            .from("/")
            .await;
    }
    device.add("test-card").await;

    // Showing the first saves what changed in the second, and everything about the screens comes back.
    let restore = async |name: &str| {
        let id = device.saved(name).await;
        device
            .post("playlist/restorations", &[("saved_playlist_id", &id)])
            .await
            .assert_redirect_back_without_errors();
    };
    restore("Day").await;
    assert_eq!(device.titles().await, ["clock", "someone/inbox"]);
    let items = device.items().await;
    assert_eq!(items[1]["duration"], 3600);
    let restored = items[1]["id"].as_u64().unwrap();
    assert_eq!(device.slots(restored).await[0]["webhook_url"], url);
    app.get(device.url("settings"))
        .acting_as(&owner().await)
        .await
        .assert_inertia()
        .equals("settings.guest_item_id", items[1]["id"].clone());
    restore("Night").await;
    assert_eq!(device.titles().await, ["test-card"]);

    // A webhook keeps working while its screen is put away, until nothing needs it...
    let stored = app.get(format!("/api/{path}")).await.assert_ok().json();
    assert_eq!(stored["merge_variables"]["a"], 1);
    app.delete(format!("/saved-playlists/{}", device.saved("Day").await))
        .acting_as(&owner().await)
        .from("/")
        .await;
    app.get(format!("/api/{path}")).await.assert_not_found();
    assert_eq!(device.titles().await, ["test-card"]);
}

#[laravel::test(app = in_london)]
async fn a_device_changes_playlist_at_set_times(app: Application) {
    // A Wednesday, when London is an hour ahead.
    at(&app, "2026-07-01T17:30:00Z");
    let device = Tester::new(&app, MAC).await;
    device.add("test-card").await;
    device.post("saved-playlists", &[("name", "Night")]).await;
    let night = device.saved("Night").await;
    let first = device.items().await[1]["id"].to_string();
    app.delete(device.url(&format!("playlist-items/{first}")))
        .acting_as(&owner().await)
        .from("/")
        .await;
    device.post("saved-playlists", &[("name", "Day")]).await;
    let day = device.saved("Day").await;
    app.delete(format!("/saved-playlists/{day}"))
        .acting_as(&owner().await)
        .from("/")
        .await;

    for (time, days) in [("18:00", &["3", "4"][..]), ("19:00", &["5"][..])] {
        let mut form = vec![("saved_playlist_id", night.as_str()), ("time", time)];
        form.extend(days.iter().map(|day| ("days[]", *day)));
        device
            .post("playlist-switches", &form)
            .await
            .assert_redirect_back_without_errors();
    }
    device
        .post("playlist-switches", &[("saved_playlist_id", &night), ("time", "18:00")])
        .await
        .assert_redirect_back_with_errors(&["days"]);

    // Today's first time has already passed in London, so it waits for tomorrow's...
    device.check_in().await;
    assert_eq!(device.titles().await, ["clock"]);
    device
        .page("")
        .await
        .assert_inertia()
        .equals("next_switch.time", "Thursday at 18:00")
        .equals("next_switch.playlist", "Night");
    at(&app, "2026-07-02T16:59:59Z");
    device.check_in().await;
    assert_eq!(device.titles().await, ["clock"]);
    at(&app, "2026-07-02T17:00:00Z");
    device.check_in().await;
    assert_eq!(device.titles().await, ["clock", "test-card"]);

    // ...and keeps the screens that were there, which nobody had saved. Showing them again lasts until the next time.
    let before = format!("{} before Night", device.setup["friendly_id"].as_str().unwrap());
    let before = device.saved(&before).await;
    device
        .post("playlist/restorations", &[("saved_playlist_id", &before)])
        .await;
    at(&app, "2026-07-03T17:59:00Z");
    device.check_in().await;
    assert_eq!(device.titles().await, ["clock"]);
    at(&app, "2026-07-05T12:00:00Z");
    device.check_in().await;
    assert_eq!(device.titles().await, ["clock", "test-card"]);
}

#[laravel::test(app = in_london)]
async fn weekly_playlists_wait_for_ones_with_dates(app: Application) {
    at(&app, "2026-12-01T12:00:00Z");
    let device = Tester::new(&app, MAC).await;
    device.post("saved-playlists", &[("name", "Usual")]).await;
    device.add("test-card").await;
    device.post("saved-playlists", &[("name", "Festive")]).await;
    let (usual, festive) = (device.saved("Usual").await, device.saved("Festive").await);
    device
        .post("playlist/restorations", &[("saved_playlist_id", &usual)])
        .await;

    let dated = |last| {
        [
            ("saved_playlist_id", festive.as_str()),
            ("time", "09:00"),
            ("has_dates", "true"),
            ("first_date", "2026-12-20"),
            ("last_date", last),
            ("every_year", "true"),
        ]
    };
    device
        .post("playlist-switches", &dated(""))
        .await
        .assert_redirect_back_with_errors(&["last_date"]);
    device
        .post("playlist-switches", &dated("2027-01-03"))
        .await
        .assert_redirect_back_without_errors();

    // It starts on the first day, runs past New Year and ends at its time on the last...
    let shows_at = async |time: &str| {
        at(&app, time);
        device.check_in().await;
        device.titles().await.len()
    };
    assert_eq!(shows_at("2026-12-20T08:59:00Z").await, 1);
    assert_eq!(shows_at("2026-12-20T09:00:00Z").await, 2);
    device
        .page("?at=2027-01-01T12:00")
        .await
        .assert_inertia()
        .equals("next_switch.time", "Sunday at 09:00")
        .equals("next_switch.playlist", "Usual");
    assert_eq!(shows_at("2027-01-03T08:59:00Z").await, 2);
    // ...going back to what was there before it, as there's nothing weekly.
    assert_eq!(shows_at("2027-01-03T09:00:00Z").await, 1);

    // Next year, a weekly one waits until it ends, even if the device misses the end by a few days.
    let mut weekly = vec![("saved_playlist_id", usual.as_str()), ("time", "07:00")];
    weekly.extend(["1", "2", "3", "4", "5", "6", "7"].map(|day| ("days[]", day)));
    device
        .post("playlist-switches", &weekly)
        .await
        .assert_redirect_back_without_errors();
    assert_eq!(shows_at("2027-12-19T12:00:00Z").await, 1);
    assert_eq!(shows_at("2027-12-21T12:00:00Z").await, 2);
    assert_eq!(shows_at("2027-12-28T07:30:00Z").await, 2);
    assert_eq!(shows_at("2028-01-06T12:00:00Z").await, 1);
}

#[laravel::test]
async fn each_place_can_choose_how_often_it_fetches(app: Application) {
    at(&app, "2026-07-01T12:00:00Z");
    install(
        "someone/counter",
        "export default definePlugin({
            refresh: 3600,
            async data({ previous }: any) { return (previous ?? 0) + 1; },
            render: (count: number) => <Text size={99}>{count}</Text>,
        });",
    )
    .await;
    let device = Tester::new(&app, MAC).await;
    let item = device.add("someone/counter").await;
    let preview = async || {
        app.get(device.url(&format!("playlist-items/{item}/preview")))
            .acting_as(&owner().await)
            .await
            .bytes()
            .to_vec()
    };
    let builder = app
        .get(device.url("playlist-items/create"))
        .acting_as(&owner().await)
        .await;
    let catalogue = builder.assert_inertia().prop("catalogue").unwrap().clone();
    let fetches = |name: &str| {
        let mut plugins = catalogue.as_array().unwrap().iter();
        plugins.find(|plugin| plugin["name"] == name).unwrap()["fetches"].clone()
    };
    assert_eq!(fetches("clock"), false);
    assert_eq!(fetches("someone/counter"), true);

    device
        .put(
            &format!("playlist-items/{item}"),
            &[
                ("layout", "full"),
                ("slots[0][plugin]", "someone/counter"),
                ("slots[0][refresh]", "600"),
            ],
        )
        .await
        .assert_redirect_back_without_errors();
    let first = preview().await;
    app.travel(9.minutes());
    assert!(preview().await == first);
    app.travel(2.minutes());
    assert!(preview().await != first);
}

#[laravel::test]
async fn a_button_press_can_be_quicker_than_a_scheduled_refresh(app: Application) {
    at(&app, "2026-07-01T12:00:00Z");
    let device = Tester::new(&app, MAC).await;
    device.choose("bit_depth", "2").await;
    device.choose("special_function", "next_page").await;
    device.put("refresh-rate", &[("refresh_rate", "1800")]).await;
    let sent = async |display: Value| {
        let image = app.get(display["image_url"].as_str().unwrap()).await.bytes().to_vec();
        let reader = png::Decoder::new(std::io::Cursor::new(image)).read_info().unwrap();

        (reader.info().bit_depth as u8, display["refresh_rate"].as_i64().unwrap())
    };

    assert_eq!(sent(device.click().await).await, (2, 1800));
    app.travel(1.minutes());
    device.choose("is_quick_when_pressed", "true").await;
    // The firmware flashes black and white screens too at 30 minutes, but not a second sooner...
    assert_eq!(sent(device.click().await).await, (1, 1799));
    app.travel(1.minutes());
    assert_eq!(sent(device.press(Some("true")).await).await, (1, 1799));
    app.travel(1.minutes());
    assert_eq!(sent(device.press(None).await).await, (2, 1800));

    device.put("refresh-rate", &[("refresh_rate", "3600")]).await;
    app.travel(1.minutes());
    assert_eq!(sent(device.click().await).await, (1, 3600));
}
