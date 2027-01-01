use laravel::testing::prelude::*;

/// Hosts are only checked in production, where tests can't use a database.
fn in_production() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_URL", "https://homelab.example.ts.net"),
            ("CACHE_STORE", "memory"),
            ("TRUSTED_HOSTS", "192.168.1.10, homelab"),
        ])
        .create()
}

fn behind_a_proxy() -> Application {
    app::testing::configure()
        .with_env("TRUSTED_PROXIES", "172.16.0.0/12")
        .create()
}

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

#[laravel::test(app = in_production)]
async fn a_server_can_have_more_than_one_address(app: Application) {
    for (origin, status) in [
        ("http://homelab.example.ts.net", 200),
        ("http://192.168.1.10:8000", 200),
        ("http://homelab:8000", 200),
        ("http://192.168.1.11:8000", 400),
    ] {
        app.get(format!("{origin}/api/version")).await.assert_status(status);
    }
}

#[laravel::test(app = behind_a_proxy)]
async fn images_use_https_only_if_a_trusted_proxy_says_so(app: Application) {
    for (ip, scheme) in [([192, 168, 1, 50], "http"), ([172, 18, 0, 1], "https")] {
        let setup = app
            .get("http://homelab.example.ts.net/api/setup")
            .with_ip(ip)
            .header("ID", "A4:CF:12:9B:03:7E")
            .header("X-Forwarded-Proto", "https")
            .await;

        setup.assert_ok().assert_json(json!({
            "image_url": format!("{scheme}://homelab.example.ts.net/images/hello.png"),
        }));
    }
}
