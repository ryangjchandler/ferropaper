mod common;

use app::models::{InstalledPlugin, Slot};
use app::plugins;
use laravel::http::client::{self, HttpFake};
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use common::owner;

const MAC: &str = "A4:CF:12:9B:03:7E";
const FIRST: &str = "1111111111111111111111111111111111111111";
const SECOND: &str = "2222222222222222222222222222222222222222";

const TRAINS: &str = "export default definePlugin({
    settings: { station: { label: 'Station', default: 'Leeds' } },
    render: (_, { settings }) => <Text>{settings.station}</Text>,
});
";

/// Answer as GitHub does for `someone/trains`, where `v2` is an annotated tag and `v10` starts like `v1`.
fn github(tag: &str, code: &str) -> HttpFake {
    let object = "9".repeat(40);

    client::fake()
        .with(
            "https://github.com/someone/trains/releases/latest",
            client::response().status(302).header(
                "location",
                &format!("https://github.com/Someone/Trains/releases/tag/{tag}"),
            ),
        )
        .with(
            "https://github.com/someone/trains.git/info/refs?service=git-upload-pack",
            format!(
                "001e# service=git-upload-pack\n0000015547{object} HEAD\0multi_ack\n\
                 003e{object} refs/heads/v1\n003e{object} refs/tags/v10\n003d{FIRST} refs/tags/v1\n\
                 003d{object} refs/tags/v2\n0040{SECOND} refs/tags/v2^{{}}\n0000"
            ),
        )
        .with(
            "https://raw.githubusercontent.com/someone/trains/*/plugin.tsx",
            code.to_owned(),
        )
        .with("*", 404)
}

async fn review(app: &Application, source: &str) -> Value {
    let page = app
        .get(format!("/installed-plugins/create?source={source}"))
        .acting_as(&owner().await)
        .await;
    let page = page.assert_ok().assert_inertia();
    page.component("InstalledPlugins/Create");

    json!({ "review": page.prop("review"), "plugins": page.prop("plugins"), "error": page.prop("error") })
}

async fn install(app: &Application, review: &Value) -> TestResponse {
    let field = |name: &str| review["review"][name].as_str().unwrap().to_owned();

    app.post("/installed-plugins")
        .acting_as(&owner().await)
        .from("/installed-plugins/create")
        .form([
            ("source", field("name")),
            ("commit", field("commit")),
            ("sha256", field("sha256")),
        ])
        .await
}

async fn set_up(app: &Application) -> Value {
    app.get("/api/setup").header("ID", MAC).await.assert_ok().json()
}

fn playlist(setup: &Value) -> String {
    format!("/devices/{}/playlist", setup["friendly_id"].as_str().unwrap())
}

async fn show(app: &Application, setup: &Value, plugin: &str) -> TestResponse {
    app.post(format!("{}-items", playlist(setup)))
        .acting_as(&owner().await)
        .from("/")
        .form([("layout", "full"), ("slots[0][plugin]", plugin)])
        .await
}

/// Where the first screen after the clock is.
async fn screen(app: &Application, setup: &Value) -> String {
    let page = app.get(playlist(setup)).acting_as(&owner().await).await;
    let item = page.assert_inertia().prop("items.1.id").unwrap().clone();

    format!("{}-items/{item}", playlist(setup))
}

async fn change_station(app: &Application, setup: &Value, station: &str) -> TestResponse {
    app.put(screen(app, setup).await)
        .acting_as(&owner().await)
        .from("/")
        .form([
            ("layout", "full"),
            ("slots[0][plugin]", "someone/trains"),
            ("slots[0][settings][station]", station),
        ])
        .await
}

async fn station(app: &Application, setup: &Value) -> Value {
    let builder = app
        .get(format!("{}/edit", screen(app, setup).await))
        .acting_as(&owner().await)
        .await;

    builder
        .assert_inertia()
        .prop("item.slots.0.settings.station")
        .unwrap()
        .clone()
}

#[laravel::test]
async fn a_reviewed_release_can_be_installed_and_shown(app: Application) {
    let http = github("v1", &TRAINS.replace('\n', "\r\n"));
    let setup = set_up(&app).await;

    let reviewed = review(&app, "https://github.com/Someone/Trains").await;
    assert_eq!(reviewed["review"]["name"], "someone/trains");
    assert_eq!(reviewed["review"]["version"], "v1");
    assert_eq!(reviewed["review"]["commit"], FIRST);
    assert_eq!(reviewed["review"]["installed_version"], Value::Null);
    assert_eq!(reviewed["review"]["lines"].as_array().unwrap().len(), 4);
    app.assert_database_count("installed_plugins", 0).await;

    install(&app, &reviewed).await.assert_redirect_to("/plugins");
    assert_eq!(review(&app, "someone/trains").await["review"]["is_installed"], true);
    drop(http);

    // From here on it runs from the database, without GitHub...
    let http = client::fake();
    show(&app, &setup, "someone/trains")
        .await
        .assert_redirect_to(playlist(&setup));
    change_station(&app, &setup, "Peterborough")
        .await
        .assert_redirect_back_without_errors();
    app.get(playlist(&setup))
        .acting_as(&owner().await)
        .await
        .assert_inertia()
        .equals("items.1.slots.0", "someone/trains")
        .equals("items.1.problems", json!([]))
        .equals("permission_requests", json!({}));
    assert_eq!(station(&app, &setup).await, "Peterborough");
    app.get("/plugins")
        .acting_as(&owner().await)
        .await
        .assert_inertia()
        .equals(
            "installed",
            json!([{ "name": "someone/trains", "version": "v1", "commit": FIRST }]),
        );
    let screen = app.get("/previews/someone/trains").acting_as(&owner().await).await;
    screen.assert_ok().assert_header("content-type", "image/png");
    http.assert_nothing_sent();

    app.delete("/installed-plugins/someone/trains")
        .acting_as(&owner().await)
        .from("/")
        .await
        .assert_redirect_back_without_errors();
    app.get("/plugins")
        .acting_as(&owner().await)
        .await
        .assert_inertia()
        .equals("installed", json!([]));
    app.assert_database_count("playlist_items", 1).await;
}

#[laravel::test]
async fn only_what_was_reviewed_is_installed(app: Application) {
    let http = github("v1", TRAINS);
    let reviewed = review(&app, "someone/trains").await;
    drop(http);

    // The same commit with other code, then the same code in another commit...
    for (tag, code) in [
        ("v1", "export default definePlugin({ render: () => null });"),
        ("v2", TRAINS),
    ] {
        let _http = github(tag, code);

        install(&app, &reviewed)
            .await
            .assert_redirect_back_with_errors(&["source"]);
    }

    app.assert_database_count("installed_plugins", 0).await;
}

#[laravel::test]
async fn an_update_shows_what_changed_and_keeps_settings(app: Application) {
    let http = github("v1", TRAINS);
    let setup = set_up(&app).await;
    let reviewed = review(&app, "someone/trains").await;
    install(&app, &reviewed).await;
    show(&app, &setup, "someone/trains").await;
    change_station(&app, &setup, "York").await;
    drop(http);

    let added = "({\n    permissions: { hosts: ['trains.example'] },";
    let _http = github("v2", &TRAINS.replacen("({", added, 1));
    let reviewed = review(&app, "someone/trains").await;
    let update = &reviewed["review"];
    assert_eq!(update["commit"], SECOND);
    assert_eq!(update["installed_version"], "v1");
    assert_eq!(update["is_replaced"], false);
    assert_eq!(update["permissions"]["hosts"][0]["is_new"], true);
    let line = &update["lines"][1];
    assert_eq!((&line["kind"], &line["number"]), (&json!("added"), &json!(2)));
    assert_eq!(
        update["lines"][0]["parts"][0],
        json!({ "kind": "keyword", "text": "export" })
    );
    assert_eq!(update["lines"][2]["kind"], "same");

    // Looking at an update doesn't install it...
    let home = app.get("/plugins").acting_as(&owner().await).await;
    home.assert_inertia().equals("installed.0.version", "v1");

    install(&app, &reviewed).await.assert_redirect_to("/plugins");
    app.get("/plugins")
        .acting_as(&owner().await)
        .await
        .assert_inertia()
        .equals("installed.0.version", "v2");
    assert_eq!(station(&app, &setup).await, "York");
    app.assert_database_count("installed_plugins", 1).await;
}

#[laravel::test]
async fn a_repository_can_have_several_plugins(app: Application) {
    let latest = client::response()
        .status(302)
        .header("location", "https://github.com/someone/plugins/releases/tag/v1");
    let http = client::fake()
        .with("github.com/someone/plugins/releases/latest", latest)
        .with("plugins.git/info/refs*", format!("003d{FIRST} refs/tags/v1\n0000"))
        .with(
            &format!("/{FIRST}/ferropaper.json"),
            json!({ "plugins": ["trains", "uk/buses"] }),
        )
        .with(&format!("/{FIRST}/trains/plugin.tsx"), TRAINS)
        .with(
            &format!("/{FIRST}/uk/buses/plugin.jsx"),
            "export default definePlugin({ render: () => { throw new Error('No buses'); } });",
        )
        .with("*", 404);

    let choices = review(&app, "someone/plugins").await;
    assert_eq!(
        choices["plugins"],
        json!(["someone/plugins/trains", "someone/plugins/uk/buses"])
    );
    assert_eq!(choices["review"], Value::Null);
    assert_eq!(choices["error"], Value::Null);

    for name in ["someone/plugins/trains", "someone/plugins/uk/buses"] {
        let reviewed = review(&app, name).await;
        assert_eq!(reviewed["review"]["name"], name);
        install(&app, &reviewed).await.assert_redirect_to("/plugins");
    }
    let error = review(&app, "someone/plugins/boats").await["error"].clone();
    assert!(error.as_str().unwrap().contains("has no boats/plugin.tsx"), "{error}");
    drop(http);

    app.get("/previews/someone/plugins/trains")
        .acting_as(&owner().await)
        .await
        .assert_ok();
    let error = plugins::render(&Slot::new("someone/plugins/uk/buses".to_owned()), (800, 480), 1, false)
        .await
        .unwrap()
        .drawing
        .unwrap_err();
    assert!(error.starts_with("uk/buses/plugin.jsx:1:"), "{error}");

    // Each one is separate from then on...
    app.delete("/installed-plugins/someone/plugins/trains")
        .acting_as(&owner().await)
        .from("/")
        .await;
    app.get("/plugins")
        .acting_as(&owner().await)
        .await
        .assert_inertia()
        .equals(
            "installed",
            json!([{ "name": "someone/plugins/uk/buses", "version": "v1", "commit": FIRST }]),
        );
}

#[laravel::test]
async fn a_list_of_plugins_has_to_make_sense(app: Application) {
    for (list, expected) in [
        ("{", "ferropaper.json: "),
        (r#"{ "plugin": ["trains"] }"#, "missing field `plugins`"),
        (r#"{ "plugins": [] }"#, "doesn't list any plugins"),
        (r#"{ "plugins": ["trains", "../other"] }"#, "`../other` must be"),
        (r#"{ "plugins": ["Trains"] }"#, "`Trains` must be"),
    ] {
        let latest = client::response()
            .status(302)
            .header("location", "https://github.com/someone/plugins/releases/tag/v1");
        let _http = client::fake()
            .with("github.com/someone/plugins/releases/latest", latest)
            .with("plugins.git/info/refs*", format!("003d{FIRST} refs/tags/v1\n0000"))
            .with("/ferropaper.json", list)
            .with("*", 404);
        let error = review(&app, "someone/plugins").await["error"].clone();

        assert!(error.as_str().unwrap().contains(expected), "{expected}: {error}");
    }
}

#[laravel::test]
async fn a_changed_copy_or_release_is_noticed(app: Application) {
    let _http = github("v1", TRAINS);
    let reviewed = review(&app, "someone/trains").await;
    install(&app, &reviewed).await;

    let plugin = async || InstalledPlugin::query().first_or_fail().await.unwrap();

    // As if the tag had pointed to another commit when it was installed...
    let mut installed = plugin().await;
    update!(installed { commit: SECOND }).await.unwrap();
    let reviewed = review(&app, "someone/trains").await;
    assert_eq!(reviewed["review"]["is_replaced"], true);
    assert_eq!(reviewed["review"]["is_installed"], false);

    app.get("/previews/someone/trains")
        .acting_as(&owner().await)
        .await
        .assert_ok();
    let mut installed = plugin().await;
    update!(installed {
        code: TRAINS.replace("Leeds", "Hull")
    })
    .await
    .unwrap();
    let error = plugins::render(&Slot::new("someone/trains".to_owned()), (800, 480), 1, false)
        .await
        .unwrap()
        .drawing
        .unwrap_err();
    assert!(error.contains("has changed since it was installed"), "{error}");
}

#[laravel::test]
async fn problems_with_a_release_are_explained(app: Application) {
    let redirect = |location: &str| client::response().status(302).header("location", location);

    for (response, expected) in [
        (client::response().status(404), "no public repository"),
        (
            redirect("https://github.com/someone/trains/releases"),
            "has no releases yet",
        ),
        (
            redirect("https://github.com/other/trains/releases/tag/v1"),
            "has moved to other/trains",
        ),
        (
            redirect("https://github.com/someone/trains/releases/tag/v3"),
            "no commit for v3",
        ),
        (client::response().status(429), "status 429"),
    ] {
        let _http = client::fake()
            .with("github.com/someone/trains/releases/latest", response)
            .with("*", "0000");
        let error = review(&app, "someone/trains").await["error"].clone();

        assert!(error.as_str().unwrap().contains(expected), "{expected}: {error}");
    }

    for (code, expected) in [
        ("export default definePlugin({", "plugin.tsx:1"),
        ("export const render = () => null;", "export default definePlugin"),
        (
            "// \u{202e}\nexport default definePlugin({ render: () => null });",
            "Line 1 has a hidden",
        ),
        (
            "\r\n// \rexport default definePlugin({ render: () => null });",
            "Line 2 has a hidden",
        ),
        (
            "// \u{2028}export default definePlugin({ render: () => null });",
            "Line 1 has a hidden",
        ),
        (
            "export default definePlugin({ permissions: { hosts: [host] } });",
            "out in full",
        ),
        (&"/".repeat(256 * 1024 + 1), "more than 256 KB"),
    ] {
        let _http = github("v1", code);
        let props = review(&app, "someone/trains").await;

        assert!(
            props["error"].as_str().unwrap().contains(expected),
            "{expected}: {props}"
        );
        assert_eq!(props["review"], Value::Null);
    }

    let http = client::fake();
    let error = review(&app, "https://evil.example/a/b").await["error"].clone();
    assert!(error.as_str().unwrap().contains("Enter a GitHub repository"));
    http.assert_nothing_sent();
}
