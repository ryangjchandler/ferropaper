use app::models::User;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

const MAC: &str = "A4:CF:12:9B:03:7E";

async fn sign_in(app: &Application, username: &str, password: &str) -> TestResponse {
    app.post("/login")
        .from("/login")
        .form([("username", username), ("password", password)])
        .await
}

#[laravel::test]
async fn only_devices_get_in_without_signing_in(app: Application) {
    let setup = app.get("/api/setup").header("ID", MAC).await.assert_ok().json();
    let display = app
        .get("/api/display")
        .header("ID", MAC)
        .header("Access-Token", setup["api_key"].as_str().unwrap())
        .await
        .assert_ok()
        .json();
    app.get(display["image_url"].as_str().unwrap()).await.assert_ok();

    let device = format!("/devices/{}", setup["friendly_id"].as_str().unwrap());
    for path in ["/", "/plugins", "/previews/clock", "/custom-plugins/create", "/account"] {
        app.get(path).await.assert_redirect_to("/login");
    }
    for page in ["playlist", "settings", "logs", "mirror"] {
        app.get(format!("{device}/{page}")).await.assert_redirect_to("/login");
    }
    app.delete(&device).await.assert_redirect_to("/login");
    app.post("/custom-plugins")
        .form([("name", "demo")])
        .await
        .assert_redirect_to("/login");
    app.get("/api/previews/clock").await.assert_not_found();

    app.assert_database_count("devices", 1).await;
    app.assert_database_count("custom_plugins", 0).await;
}

#[laravel::test]
async fn the_first_start_creates_a_user_whose_password_can_be_reset(app: Application) -> laravel::Result<()> {
    app.tick("create-first-user").await?;
    let first = User::query().first_or_fail().await?;
    assert_eq!(first.username, "admin");

    let mut passwords = Vec::new();
    for _ in 0..2 {
        let reset = app.command("user:reset-password").await;
        reset.assert_successful().assert_output_contains("Username: admin");
        let (_, password) = reset.output().split_once("Password: ").unwrap();
        passwords.push(password.trim().to_owned());
    }

    sign_in(&app, "admin", &passwords[0])
        .await
        .assert_redirect_back_with_errors(&["username"])
        .assert_guest();
    sign_in(&app, "admin", &passwords[1])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&first);

    // Starting again leaves them alone...
    app.tick("create-first-user").await?;
    app.assert_database_count("users", 1).await;
    sign_in(&app, "admin", &passwords[1]).await.assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn a_username_and_password_can_be_changed(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        username: "admin",
        password: "old-password"
    })
    .await?;
    let elsewhere = sign_in(&app, "admin", "old-password").await;
    let here = sign_in(&app, "admin", "old-password").await;

    // An email address is a username too...
    app.put("/account/username")
        .with_cookies_from(&here)
        .from("/account")
        .form([("username", "ryan@example.com")])
        .await
        .assert_redirect_back_without_errors();

    for (current, confirmation, field) in [
        ("wrong", "new-password", "current_password"),
        ("old-password", "different", "password"),
    ] {
        app.put("/account/password")
            .with_cookies_from(&here)
            .from("/account")
            .form([
                ("current_password", current),
                ("password", "new-password"),
                ("password_confirmation", confirmation),
            ])
            .await
            .assert_redirect_back_with_errors(&[field]);
    }
    let changed = app
        .put("/account/password")
        .with_cookies_from(&here)
        .from("/account")
        .form([
            ("current_password", "old-password"),
            ("password", "new-password"),
            ("password_confirmation", "new-password"),
        ])
        .await;
    changed.assert_redirect_back_without_errors();

    app.get("/").with_cookies_from(&changed).await.assert_ok();
    app.get("/")
        .with_cookies_from(&elsewhere)
        .await
        .assert_redirect_to("/login");
    sign_in(&app, "admin", "new-password").await.assert_guest();
    sign_in(&app, "ryan@example.com", "old-password").await.assert_guest();
    sign_in(&app, "ryan@example.com", "new-password")
        .await
        .assert_authenticated_as(&user);

    Ok(())
}
