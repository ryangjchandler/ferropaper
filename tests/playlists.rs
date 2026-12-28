use laravel::http::client;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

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
        let page = self.app.get(self.url(&format!("playlist{query}"))).await;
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
            .from("/")
            .form([("layout", "full"), ("plugins[]", plugin)])
            .await
            .assert_redirect_back_without_errors();

        self.items().await.last().unwrap()["id"].as_u64().unwrap()
    }

    async fn put(&self, path: &str, form: &[(&str, &str)]) -> TestResponse {
        self.app.put(self.url(path)).from("/").form(form.to_vec()).await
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
        .await
        .assert_not_found();
    assert_eq!(other.items().await.len(), 1);

    device.add("test-card").await;
    app.post(device.url("playlist/copies"))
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
        .from("/")
        .form([("request", r#"{"hosts":["api.open-meteo.com"],"secrets":{}}"#)])
        .await;

    assert_eq!(device.next().await, Some(clock));
    app.travel(1.minutes());
    assert_eq!(device.next().await, Some(clock));
    assert!(device.page("").await.text().contains("status 503"));
    app.get(device.url("timeline"))
        .await
        .assert_inertia()
        .equals("check_ins.0.screen", "Clock")
        .equals("check_ins.0.passed_over.0.screen", "Weather")
        .equals("newer", Value::Null);
    app.get(device.url("logs?source=plugin"))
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
        .from("/")
        .form([
            ("layout", "1Lx2R"),
            ("plugins[]", "clock"),
            ("plugins[]", "weather"),
            ("plugins[]", "weather"),
        ])
        .await
        .assert_redirect_back_without_errors();
    let item = device.items().await[1]["id"].as_u64().unwrap();

    // Each place has its own settings...
    device
        .put(
            &format!("playlist-items/{item}"),
            &[
                ("name", "Travel"),
                ("slots[0][settings][none]", ""),
                ("slots[1][settings][place]", "Lima"),
                ("slots[1][settings][latitude]", "-12"),
                ("slots[1][settings][longitude]", "-77"),
                ("slots[2][settings][place]", "Oslo"),
                ("slots[2][settings][latitude]", "60"),
                ("slots[2][settings][longitude]", "11"),
            ],
        )
        .await
        .assert_redirect_back_without_errors();
    device
        .page("")
        .await
        .assert_inertia()
        .equals("items.1.name", "Travel")
        .equals("items.1.slots.1.settings.0.value", "Lima")
        .equals("items.1.slots.2.settings.0.value", "Oslo");
    http.assert_nothing_sent();

    // ...and the parts that work are shown.
    app.get(device.url(&format!("playlist-items/{item}/preview")))
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    app.travel(1.minutes());
    assert_eq!(device.next().await, Some(item));

    device
        .put(
            &format!("playlist-items/{item}"),
            &[("slots[0][settings][none]", ""), ("slots[1][settings][latitude]", "91")],
        )
        .await
        .assert_redirect_back_with_errors(&["slots.1.settings.latitude"]);
    app.post(device.url("playlist-items"))
        .from("/")
        .form([("layout", "2x2"), ("plugins[]", "clock")])
        .await
        .assert_redirect_back_with_errors(&["plugins"]);
}
