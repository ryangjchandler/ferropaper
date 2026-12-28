use laravel::foundation::ApplicationBuilder;
use laravel::time::ToSpan;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::{mail, routes};

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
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
                .every(5.minutes(), mail::report_offline)
                .name("report-offline")
                .when(|host| host.is_server());
        })
        .with_middleware(|middleware, config| {
            // A dev portal ends HTTPS on this machine. Laravel Cloud trusts its own proxies...
            if config.app.env.is_local() {
                middleware.trust_proxies(["127.0.0.1", "::1"]);
            }

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
