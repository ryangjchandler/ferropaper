use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{
    devices, installed_plugins, plugin, plugin_approvals, plugin_settings, quiet_hours, refresh_rate,
};

pub fn routes(route: &mut Router) {
    route.get("/", devices::index);
    route.put("/devices/{device:friendly_id}/plugin", plugin::update);
    route.put("/devices/{device:friendly_id}/refresh-rate", refresh_rate::update);
    route.put("/devices/{device:friendly_id}/quiet-hours", quiet_hours::update);
    route.delete("/devices/{device:friendly_id}/quiet-hours", quiet_hours::destroy);

    route.put(
        "/devices/{device:friendly_id}/settings/{*plugin}",
        plugin_settings::update,
    );

    route.put("/plugins/{plugin}/approval", plugin_approvals::update);
    route.delete("/plugins/{plugin}/approval", plugin_approvals::destroy);

    // Both of these fetch from GitHub, so limit how fast...
    route
        .get("/installed-plugins/create", installed_plugins::create)
        .middleware(Throttle::per_minute(20).bucket("installed-plugins"));
    route
        .post("/installed-plugins", installed_plugins::store)
        .middleware(Throttle::per_minute(20).bucket("installed-plugins"));
    route.delete("/installed-plugins/{*name}", installed_plugins::destroy);

    route.fallback(async || laravel::abort(404));
}
