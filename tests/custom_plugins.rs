mod common;

use app::models::CustomPlugin;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use common::owner;

async fn save(app: &Application, code: &str) {
    app.put("/custom-plugins/demo")
        .acting_as(&owner().await)
        .from("/")
        .form([("code", code)])
        .await
        .assert_redirect_back_without_errors();
}

/// What the editor shows after running the plugin.
async fn run(app: &Application) -> Value {
    let page = app.get("/custom-plugins/demo/edit").acting_as(&owner().await).await;

    page.assert_ok()
        .assert_inertia()
        .load_deferred_props()
        .await
        .prop("run")
        .unwrap()
        .clone()
}

async fn add(app: &Application, form: &[(&str, &str)]) -> TestResponse {
    app.post("/custom-plugins")
        .acting_as(&owner().await)
        .from("/")
        .form(form.to_vec())
        .await
}

#[laravel::test]
async fn a_plugin_can_be_written_in_the_browser(app: Application) {
    add(&app, &[("name", "demo")])
        .await
        .assert_redirect_to("/custom-plugins/demo/edit");
    assert!(run(&app).await["image"].as_str().unwrap().starts_with("data:image/png"));

    save(
        &app,
        "export default definePlugin({
            data: () => { console.log('got', { a: 1 }); return { b: 2 }; },
            render: () => { console.warn('drawing'); return <Text>x</Text>; },
        });",
    )
    .await;
    let result = run(&app).await;
    assert_eq!(
        result["messages"][0],
        json!({ "level": "log", "text": "got {\"a\":1}" })
    );
    assert_eq!(result["messages"][1], json!({ "level": "warn", "text": "drawing" }));
    assert_eq!(result["data"], "{\n  \"b\": 2\n}");

    // Work that isn't finished can be saved, and says what's wrong...
    save(&app, "export default definePlugin({ render: () => {\n  nope();\n} });").await;
    let result = run(&app).await;
    assert_eq!(result["problem"], "demo.tsx:2:3: nope is not defined");
    assert_eq!(result["image"], Value::Null);

    app.get("/plugin-files/demo")
        .acting_as(&owner().await)
        .await
        .assert_ok()
        .assert_header("content-disposition", "attachment; filename=\"demo.tsx\"")
        .assert_see("nope()");
}

#[laravel::test]
async fn names_are_checked_when_a_plugin_is_created(app: Application) {
    for name in ["", "Demo", "a/b", "../x", "clock"] {
        add(&app, &[("name", name)])
            .await
            .assert_redirect_back_with_errors(&["name"]);
    }
    add(&app, &[("name", "demo"), ("from", "clock")])
        .await
        .assert_redirect_to("/custom-plugins/demo/edit");

    let clock = std::fs::read_to_string("plugins/clock.tsx").unwrap();
    assert_eq!(CustomPlugin::query().first_or_fail().await.unwrap().code, clock);
    app.get("/custom-plugins/clock/edit")
        .acting_as(&owner().await)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn a_written_plugin_still_waits_to_be_allowed(app: Application) {
    let requests = client::fake().with("example.com/*", client::response().body("hello"));
    let asks = "export default definePlugin({
            permissions: { hosts: ['example.com'] },
            data: async () => (await fetch('https://example.com/a')).text(),
            render: (text) => <Text>{text}</Text>,
        });";
    create!(CustomPlugin {
        name: "demo",
        code: asks
    })
    .await
    .unwrap();

    assert_eq!(run(&app).await["image"], Value::Null);
    requests.assert_sent_count(0);

    let page = app.get("/custom-plugins/demo/edit").acting_as(&owner().await).await;
    let request = page
        .assert_inertia()
        .prop("permission_request.request")
        .unwrap()
        .clone();
    app.put("/plugins/demo/approval")
        .acting_as(&owner().await)
        .from("/")
        .form([("request", request.as_str().unwrap())])
        .await
        .assert_redirect_back_without_errors();
    assert_eq!(run(&app).await["data"], "\"hello\"");

    // A plugin that reuses the name starts over...
    app.delete("/custom-plugins/demo")
        .acting_as(&owner().await)
        .await
        .assert_redirect_to("/plugins");
    add(&app, &[("name", "demo"), ("code", asks)]).await;
    assert_eq!(run(&app).await["image"], Value::Null);
}
