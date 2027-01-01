mod common;

use std::io::Cursor;

use app::models::CustomPlugin;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

use common::owner;

const MAC: &str = "A4:CF:12:9B:03:7E";

struct Tester {
    app: Application,
    setup: Value,
}

impl Tester {
    /// A device whose playlist has only a screen that's always black.
    async fn new(app: &Application) -> Self {
        app.travel_to("2026-07-01T12:00:00Z".parse::<Timestamp>().unwrap());
        write(
            "black",
            "export default definePlugin({ render: () => <rect width=\"800\" height=\"480\" /> });",
        )
        .await;
        let setup = app.get("/api/setup").header("ID", MAC).await.assert_ok().json();
        let device = Self {
            app: app.clone(),
            setup,
        };
        let clock = device.items().await[0]["id"].clone();
        app.delete(device.url(&format!("playlist-items/{clock}")))
            .acting_as(&owner().await)
            .from("/")
            .await;
        app.post(device.url("playlist-items"))
            .acting_as(&owner().await)
            .from("/")
            .form([("layout", "full"), ("slots[0][plugin]", "black")])
            .await
            .assert_redirect_to(device.url("playlist"));

        device
    }

    fn url(&self, path: &str) -> String {
        format!("/devices/{}/{path}", self.setup["friendly_id"].as_str().unwrap())
    }

    async fn items(&self) -> Vec<Value> {
        let page = self.app.get(self.url("playlist")).acting_as(&owner().await).await;

        page.assert_ok()
            .assert_inertia()
            .prop("items")
            .unwrap()
            .as_array()
            .unwrap()
            .clone()
    }

    async fn put(&self, path: &str, form: &[(&str, &str)]) -> TestResponse {
        self.app
            .put(self.url(path))
            .acting_as(&owner().await)
            .from("/")
            .form(form.to_vec())
            .await
    }

    /// Check in, and get the rows of 100 bytes that make up the screen. A white pixel is a 1.
    async fn screen(&self) -> Vec<Vec<u8>> {
        let display: Value = self
            .app
            .get("/api/display")
            .header("ID", MAC)
            .header("Access-Token", self.setup["api_key"].as_str().unwrap())
            .header("Battery-Voltage", "3.8")
            .header("RSSI", "-58")
            .await
            .assert_ok()
            .json();
        let image = self
            .app
            .get(display["image_url"].as_str().unwrap())
            .await
            .bytes()
            .to_vec();
        let mut reader = png::Decoder::new(Cursor::new(image)).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut pixels).unwrap();

        pixels.chunks(100).map(<[u8]>::to_vec).collect()
    }
}

async fn write(name: &str, code: &str) {
    create!(CustomPlugin {
        name: name.to_owned(),
        code: code.to_owned()
    })
    .await
    .unwrap();
}

fn is(row: &[u8], color: u8) -> bool {
    row.iter().all(|byte| *byte == color)
}

#[laravel::test]
async fn a_status_bar_sits_above_the_screens_that_want_one(app: Application) {
    let device = Tester::new(&app).await;
    assert!(is(&device.screen().await[0], 0));

    device
        .put("settings", &[("shows_status_bar", "true")])
        .await
        .assert_redirect_back_without_errors();
    let screen = device.screen().await;
    // The last update is on the left, the battery on the right and nothing is between them, then comes the line...
    assert!(is(&screen[0], 255));
    assert!(!screen[..28].iter().all(|row| is(&row[..30], 255)));
    assert!(!screen[..28].iter().all(|row| is(&row[80..], 255)));
    assert!(screen[..28].iter().all(|row| is(&row[30..80], 255)));
    assert!(screen[28..].iter().all(|row| is(row, 0)));

    let item = device.items().await[0]["id"].clone();
    device
        .put(
            &format!("playlist-items/{item}"),
            &[
                ("layout", "full"),
                ("slots[0][plugin]", "black"),
                ("look[shows_status_bar]", "false"),
            ],
        )
        .await
        .assert_redirect_back_without_errors();
    assert!(is(&device.screen().await[0], 0));
}

#[laravel::test]
async fn a_changing_status_bar_does_not_keep_a_screen_fresh(app: Application) {
    let device = Tester::new(&app).await;
    device.put("settings", &[("shows_status_bar", "true")]).await;
    device.put("smart-skip", &[("stale_after_days", "1")]).await;

    let first = device.screen().await;
    app.travel(5.hours());
    assert_ne!(device.screen().await, first);
    assert_eq!(device.items().await[0]["is_stale"], false);

    app.travel(20.hours());
    device.screen().await;
    assert_eq!(device.items().await[0]["is_stale"], true);
}

#[laravel::test]
async fn anyone_can_write_a_widget(app: Application) {
    let device = Tester::new(&app).await;
    write(
        "wide",
        "export default definePlugin({ widget: () => <svg width={600} height={20}><rect width={600} height={20} /></svg> });",
    )
    .await;
    write("broken", "export default definePlugin({ widget: () => nope() });").await;
    write(
        "both",
        "export default definePlugin({
            data: ({ device }: any) => typeof device,
            render: () => <Text>x</Text>,
            widget: (type: string, { device: { battery, wifi } }: WidgetScreen) => {
                console.log(type, battery, wifi);
                return `${battery}%`;
            },
        });",
    )
    .await;

    // One that has no screen can't go in a playlist...
    let builder = app
        .get(device.url("playlist-items/create"))
        .acting_as(&owner().await)
        .await;
    let catalogue = builder.assert_inertia().prop("catalogue").unwrap().clone();
    let is_screen = |name: &str| {
        let mut plugins = catalogue.as_array().unwrap().iter();
        plugins.find(|plugin| plugin["name"] == name).unwrap()["is_screen"].clone()
    };
    assert_eq!((is_screen("both"), is_screen("wide")), (json!(true), json!(false)));
    app.post(device.url("playlist-items"))
        .acting_as(&owner().await)
        .from("/")
        .form([("layout", "full"), ("slots[0][plugin]", "wide")])
        .await
        .assert_redirect_back_with_errors(&["slots"]);
    // ...nor can a screen go in the status bar.
    device
        .put("status-bar", &[("left[0][plugin]", "black")])
        .await
        .assert_redirect_back_with_errors(&["left"]);

    let bar = [
        ("left[0][plugin]", "broken"),
        ("left[1][plugin]", "wide"),
        ("right[0][plugin]", "wide"),
        ("right[1][plugin]", "both"),
    ];
    device
        .put("status-bar", &bar)
        .await
        .assert_redirect_back_without_errors();
    let preview = app
        .post(device.url("status-bar/previews"))
        .acting_as(&owner().await)
        .form(bar)
        .await;
    // Those that work still show...
    assert_eq!(
        preview.assert_ok().json()["problems"],
        json!({
            "left.0": { "plugin": "broken", "message": "broken.tsx:1:45: nope is not defined", "is_skip": false },
            "right.0": { "plugin": "wide", "message": "There's no room for it in the status bar", "is_skip": true },
        })
    );

    // The editor draws either, and only a widget sees the readings...
    let editor = app
        .get("/custom-plugins/both/edit?widget=true")
        .acting_as(&owner().await)
        .await;
    let editor = editor.assert_inertia().load_deferred_props().await;
    assert_eq!(editor.prop("run").unwrap()["messages"][0]["text"], "undefined 80 -58");

    app.delete("/custom-plugins/wide")
        .acting_as(&owner().await)
        .from("/")
        .await;
    app.get(device.url("status-bar"))
        .acting_as(&owner().await)
        .await
        .assert_inertia()
        .equals("bar.left", json!([{ "plugin": "broken", "settings": {} }]))
        .equals("bar.right", json!([{ "plugin": "both", "settings": {} }]));
}

#[laravel::test]
async fn the_status_bar_says_how_old_the_data_is(app: Application) {
    let device = Tester::new(&app).await;
    write(
        "news",
        "export default definePlugin({
            refresh: 1800,
            data: () => 1,
            render: (_: number, { updated }: Screen) =>
            <rect width='800' height='480' fill={updated ? 'black' : 'white'} />,
        });",
    )
    .await;
    let black = device.items().await[0]["id"].clone();
    app.delete(device.url(&format!("playlist-items/{black}")))
        .acting_as(&owner().await)
        .from("/")
        .await;
    app.post(device.url("playlist-items"))
        .acting_as(&owner().await)
        .from("/")
        .form([("layout", "full"), ("slots[0][plugin]", "news")])
        .await
        .assert_redirect_to(device.url("playlist"));

    // The plugin says it, until the status bar does...
    assert!(is(&device.screen().await[100], 0));
    device.put("settings", &[("shows_status_bar", "true")]).await;
    let first = device.screen().await;
    assert!(is(&first[100], 255));

    // ...which goes by when the data was fetched, not when the screen was sent.
    app.travel(10.minutes());
    assert_eq!(device.screen().await, first);
    app.travel(25.minutes());
    assert_ne!(device.screen().await, first);

    device
        .put("status-bar", &[("right[0][plugin]", "battery")])
        .await
        .assert_redirect_back_without_errors();
    assert!(is(&device.screen().await[100], 0));
}

#[laravel::test]
async fn each_widget_has_its_own_settings(app: Application) {
    let device = Tester::new(&app).await;
    let greeting = "export default definePlugin({
        settings: { name: { label: 'Name', default: 'nobody' }, loud: { label: 'Loud', default: true } },
        widget: (_, { settings: { name, loud } }) => { throw new Error(`${name} ${loud}`); },
    });";
    write("greeting", greeting).await;
    let values = async || {
        let page = app.get(device.url("status-bar")).acting_as(&owner().await).await;
        let left = page.assert_inertia().prop("bar.left").unwrap().clone();

        left.as_array()
            .unwrap()
            .iter()
            .map(|widget| widget["settings"]["name"].clone())
            .collect::<Vec<Value>>()
    };

    // The same widget can be there twice, and one that was just added has its defaults...
    let bar = [
        ("left[0][plugin]", "greeting"),
        ("left[0][settings][name]", "Ada"),
        ("left[1][plugin]", "greeting"),
        ("left[1][settings][name]", "Grace"),
        ("left[1][settings][loud]", "true"),
        ("left[2][plugin]", "greeting"),
    ];
    device
        .put("status-bar", &bar)
        .await
        .assert_redirect_back_without_errors();
    let preview = app
        .post(device.url("status-bar/previews"))
        .acting_as(&owner().await)
        .form(bar)
        .await;
    let problems = preview.assert_ok().json()["problems"].clone();
    let messages: Vec<&str> = problems
        .as_object()
        .unwrap()
        .values()
        .map(|problem| problem["message"].as_str().unwrap().rsplit(": ").next().unwrap())
        .collect();
    assert_eq!(messages, ["Ada false", "Grace true", "nobody true"]);

    // A mistake says which widget it's in, and changes nothing...
    device
        .put(
            "status-bar",
            &[
                ("left[0][plugin]", "battery"),
                ("left[1][plugin]", "greeting"),
                ("left[1][settings][name]", ""),
            ],
        )
        .await
        .assert_redirect_back_with_errors(&["left.1.settings.name"]);
    assert_eq!(values().await, ["Ada", "Grace", "nobody"]);

    // While its code is broken, moving it doesn't lose what was chosen.
    let edit = async |code: &str| {
        app.put("/custom-plugins/greeting")
            .acting_as(&owner().await)
            .from("/")
            .form([("code", code)])
            .await
            .assert_redirect_back_without_errors();
    };
    device
        .put(
            "status-bar",
            &[("left[0][plugin]", "greeting"), ("left[0][settings][name]", "Ada")],
        )
        .await
        .assert_redirect_back_without_errors();
    edit(&greeting.replace("settings: {", "settings: { ...more,")).await;
    device
        .put("status-bar", &[("left[0][plugin]", "greeting")])
        .await
        .assert_redirect_back_without_errors();
    edit(greeting).await;
    assert_eq!(values().await, ["Ada"]);
}

#[laravel::test]
async fn the_status_bar_can_be_built_with_a_screen(app: Application) {
    let device = Tester::new(&app).await;
    write(
        "block",
        "export default definePlugin({
            settings: { width: { label: 'Width', default: 100 } },
            widget: (_, { settings: { width } }) => <svg width={width} height={20}><rect width={width} height={20} /></svg>,
        });",
    )
    .await;
    let bar = async || {
        let page = app.get(device.url("status-bar")).acting_as(&owner().await).await;

        page.assert_inertia().prop("bar").unwrap().clone()
    };
    let before = bar().await;
    let block = |width: Value| json!({ "plugin": "block", "settings": { "width": width } });
    let screen = |plugin: Value, status_bar: Value| {
        json!({
            "layout": "full",
            "slots": [{ "plugin": plugin }],
            "look": { "shows_status_bar": true },
            "status_bar": status_bar,
        })
    };
    let preview = async |form: Value| -> Value {
        app.post(device.url("screen-previews"))
            .acting_as(&owner().await)
            .json(form)
            .await
            .assert_ok()
            .json()
    };

    // It's drawn before the screen has a plugin, and says where each widget is...
    let blocks = json!({ "left": [block(json!(80.0)), block(json!(200.0))], "right": [block(json!(40.0)), block(json!(120.0))] });
    let drawn = preview(screen(Value::Null, blocks.clone())).await;
    assert!(drawn["image"].is_string());
    let place = |name: &str| {
        let pixels = |index: usize| (drawn["widgets"][name][index].as_f64().unwrap() * 8.0).round() as u32;

        (pixels(0), pixels(1))
    };
    assert_eq!(
        ["left.0", "left.1", "right.0", "right.1"].map(place),
        [(14, 80), (110, 200), (610, 40), (666, 120)]
    );
    // ...and keeps its room while it's empty.
    let empty = preview(screen(json!("black"), json!({ "left": [], "right": [] }))).await;
    assert_eq!((&empty["bar_height"], &empty["widgets"]), (&json!(30), &json!({})));
    assert_eq!(bar().await, before);

    // Both are saved, or neither is...
    let url = device.url("playlist-items");
    let save = async |form: Value| app.post(&url).acting_as(&owner().await).from("/").json(form).await;
    let count = device.items().await.len();
    let wrong = json!({ "left": [block(json!("wide"))] });
    save(screen(json!("black"), wrong)).await;
    save(screen(json!("nothing"), blocks.clone())).await;
    assert_eq!((device.items().await.len(), bar().await), (count, before));

    save(screen(json!("black"), blocks.clone()))
        .await
        .assert_redirect_to(device.url("playlist"));
    assert_eq!((device.items().await.len(), bar().await), (count + 1, blocks.clone()));

    // ...and a screen that says nothing about the bar leaves it alone.
    let item = device.items().await[0]["id"].clone();
    device
        .put(
            &format!("playlist-items/{item}"),
            &[("layout", "full"), ("slots[0][plugin]", "black")],
        )
        .await
        .assert_redirect_back_without_errors();
    assert_eq!(bar().await, blocks);
}
