use app::models::User;
use laravel::auth::TwoFactorCredentials;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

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
    let signed_in = sign_in(&app, "admin", &passwords[1]).await;
    signed_in.assert_authenticated();

    // They have to choose a password of their own before anything else...
    for path in ["/", "/account", "/plugins"] {
        app.get(path)
            .with_cookies_from(&signed_in)
            .await
            .assert_redirect_to("/choose-password");
    }
    let choose = async |password: &str| {
        app.post("/choose-password")
            .with_cookies_from(&signed_in)
            .from("/choose-password")
            .form([("password", password), ("password_confirmation", password)])
            .await
    };
    choose(&passwords[1])
        .await
        .assert_redirect_back_with_errors(&["password"]);
    let chosen = choose("my-own-password").await;
    chosen.assert_redirect_to("/");
    app.get("/").with_cookies_from(&chosen).await.assert_ok();

    // And only once, because this doesn't ask for the current one...
    app.post("/choose-password")
        .with_cookies_from(&chosen)
        .form([("password", "another-one"), ("password_confirmation", "another-one")])
        .await
        .assert_redirect_to("/account");
    sign_in(&app, "admin", "another-one").await.assert_guest();
    sign_in(&app, "admin", "my-own-password").await.assert_authenticated();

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
        .form([("username", "Ryan@example.com")])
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
    sign_in(&app, "RYAN@example.com", "new-password")
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn two_factor_takes_a_password_and_a_code_to_turn_on(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        username: "admin",
        password: "password"
    })
    .await?;
    let is_on = async || User::find_or_fail(user.id).await.unwrap().has_two_factor();
    let here = sign_in(&app, "admin", "password").await;
    let setup = async |password: &str| {
        app.post("/account/two-factor")
            .with_cookies_from(&here)
            .from("/account")
            .form([("current_password", password)])
            .await
    };

    setup("wrong")
        .await
        .assert_redirect_back_with_errors(&["current_password"]);
    let started = setup("password").await;
    started.assert_redirect_back_without_errors();
    app.get("/account")
        .with_cookies_from(&here)
        .await
        .assert_inertia()
        .has_flash("two_factor_setup.key")
        .equals("recovery_codes_left", Value::Null);
    // Until they enter a code, a password is enough...
    sign_in(&app, "admin", "password").await.assert_authenticated();

    let confirm = async |code: &str| {
        app.post("/account/two-factor/confirmation")
            .with_cookies_from(&here)
            .from("/account")
            .form([("code", code)])
            .await
    };
    confirm("abcdef").await.assert_redirect_back_with_errors(&["code"]);
    assert!(!is_on().await);
    // This starts a new session...
    let here = confirm(&started.two_factor_code()).await;
    here.assert_redirect_back_without_errors();
    assert!(is_on().await);

    // The recovery codes show once, and never as props, which browsers keep...
    let account = async || app.get("/account").with_cookies_from(&here).await;
    account()
        .await
        .assert_inertia()
        .has_flash("recovery_codes.7")
        .equals("recovery_codes_left", 8)
        .missing("recovery_codes");
    account().await.assert_inertia().missing_flash("recovery_codes");

    // Canceling a setup isn't a way around the password...
    app.delete("/account/two-factor/setup").with_cookies_from(&here).await;
    for (password, stays_on) in [("wrong", true), ("password", false)] {
        app.delete("/account/two-factor")
            .with_cookies_from(&here)
            .from("/account")
            .form([("current_password", password)])
            .await;
        assert_eq!(is_on().await, stays_on);
    }

    Ok(())
}

#[laravel::test]
async fn signing_in_with_two_factor_takes_both(app: Application) -> laravel::Result<()> {
    let credentials = TwoFactorCredentials::generate()?;
    let user = create!(User::factory() {
        username: "admin",
        password: "password",
        two_factor: &credentials
    })
    .await?;
    let recovery_code = &credentials.recovery_codes()[0];

    app.get("/login/code").await.assert_redirect_to("/login");
    sign_in(&app, "admin", "wrong")
        .await
        .assert_redirect_back_with_errors(&["username"]);

    for (code, is_right) in [
        ("000000x", false),
        (&credentials.current_code(), true),
        (recovery_code, true),
        // Each recovery code works once...
        (recovery_code, false),
    ] {
        let halfway = sign_in(&app, "admin", "password").await;
        halfway.assert_redirect_to("/login/code").assert_guest();
        app.get("/")
            .with_cookies_from(&halfway)
            .await
            .assert_redirect_to("/login");

        let response = app
            .post("/login/code")
            .with_cookies_from(&halfway)
            .from("/login/code")
            .form([("code", code)])
            .await;
        if is_right {
            response.assert_redirect_to("/").assert_authenticated_as(&user);
        } else {
            response.assert_redirect_back_with_errors(&["code"]).assert_guest();
        }
    }

    // A new password isn't a way around it, but someone at the server can turn it off...
    let reset = app.command("user:reset-password").await;
    let password = reset.output().split_once("Password: ").unwrap().1.trim().to_owned();
    sign_in(&app, "admin", &password)
        .await
        .assert_redirect_to("/login/code")
        .assert_guest();
    app.command("user:turn-off-two-factor").await.assert_successful();
    sign_in(&app, "admin", &password).await.assert_authenticated_as(&user);

    Ok(())
}
