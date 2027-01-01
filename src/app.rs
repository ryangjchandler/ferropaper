use laravel::foundation::ApplicationBuilder;
use laravel::time::ToSpan;
use laravel::{Application, inertia, model};
use laravel_rust_ntfy::NtfyServiceProvider;
use url::Url;

use crate::config::network::Network;
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::{alerts, routes};

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_providers(|providers| {
            providers.add(NtfyServiceProvider);
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_ticks(|ticks, _| {
            ticks
                .every(5.minutes(), alerts::report_offline)
                .name("report-offline")
                .when(|host| host.is_server());
            ticks
                .every(1.hour(), User::create_first)
                .immediately()
                .name("create-first-user")
                .when(|host| host.is_server());
        })
        .with_middleware(|middleware, config| {
            // A dev portal ends HTTPS on this machine. Laravel Cloud trusts its own proxies...
            if config.app.env.is_local() {
                middleware.trust_proxies(["127.0.0.1", "::1"]);
            }
            let network = config.section::<Network>();
            let proxies = list(&network.trusted_proxies);
            if !proxies.is_empty() {
                middleware.trust_proxies(proxies);
            }
            let mut hosts = list(&network.trusted_hosts);
            if !hosts.is_empty() {
                // These replace the host in `APP_URL`, so keep it too...
                let app_url = Url::parse(&config.app.url).ok();
                hosts.extend(app_url.as_ref().and_then(Url::host_str));
                middleware.trust_hosts(hosts);
            }

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

fn list(value: &str) -> Vec<&str> {
    value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .collect()
}

pub fn create() -> Application {
    configure().create()
}
