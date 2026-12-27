use laravel::prelude::*;

use crate::http::handlers::{devices, plugin, plugin_approvals, plugin_settings, quiet_hours, refresh_rate};

pub fn routes(route: &mut Router) {
    route.get("/", devices::index);
    route.put("/devices/{device:friendly_id}/plugin", plugin::update);
    route.put("/devices/{device:friendly_id}/refresh-rate", refresh_rate::update);
    route.put("/devices/{device:friendly_id}/quiet-hours", quiet_hours::update);
    route.delete("/devices/{device:friendly_id}/quiet-hours", quiet_hours::destroy);

    route.put(
        "/devices/{device:friendly_id}/plugins/{plugin}/settings",
        plugin_settings::update,
    );

    route.put("/plugins/{plugin}/approval", plugin_approvals::update);
    route.delete("/plugins/{plugin}/approval", plugin_approvals::destroy);

    route.fallback(async || laravel::abort(404));
}
