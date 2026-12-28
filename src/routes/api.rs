use laravel::http::middleware::{LimitBody, Throttle};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{display, logs, previews, screens, setup, webhooks};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    // Anyone who can reach the server can register a device, so limit how fast...
    route
        .get("/setup", setup::show)
        .middleware(Throttle::per_minute(10).bucket("setup"));
    route.get("/display", display::show);
    route.get("/display/current", display::current);
    route.get("/screens/{filename}", screens::show);
    route.get("/previews/{*plugin}", previews::show);
    route.post("/log", logs::store);
    route
        .post("/webhooks/{key}", webhooks::store)
        .middleware((Throttle::per_minute(60).bucket("webhooks"), LimitBody::megabytes(5)));
    route.get("/webhooks/{key}", webhooks::show);
}
