use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{display, logs, screens, setup, test_card};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    // Anyone who can reach the server can register a device, so limit how fast...
    route
        .get("/setup", setup::show)
        .middleware(Throttle::per_minute(10).bucket("setup"));
    route.get("/display", display::show);
    route.get("/screens/test-card", test_card::show);
    route.get("/screens/{timestamp}", screens::show);
    route.post("/log", logs::store);
}
