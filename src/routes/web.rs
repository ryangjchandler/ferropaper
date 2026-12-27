use laravel::prelude::*;

use crate::http::handlers::{devices, quiet_hours};

pub fn routes(route: &mut Router) {
    route.get("/", devices::index);
    route.put("/devices/{device:friendly_id}/quiet-hours", quiet_hours::update);
    route.delete("/devices/{device:friendly_id}/quiet-hours", quiet_hours::destroy);

    route.fallback(async || laravel::abort(404));
}
