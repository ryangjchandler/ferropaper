use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{
    account, custom_plugins, device_settings, devices, installed_plugins, logs, own_passwords, playlist_copies,
    playlist_item_copies, playlist_item_refreshes, playlist_item_schedules, playlist_item_visibility, playlist_items,
    playlist_restorations, playlist_switches, playlists, plugin_approvals, plugins, previews, quiet_hours,
    refresh_rate, saved_playlists, sessions, smart_skip, status_bars, timelines, two_factor,
};
use crate::http::middleware::require_own_password;

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
        route.get("/login/code", two_factor::show_challenge);
        route.post("/login/code", two_factor::challenge);
    });
    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);
        route.get("/choose-password", own_passwords::create);
        route.post("/choose-password", own_passwords::store);
        route.middleware(require_own_password).group(signed_in);
    });

    route.fallback(async || laravel::abort(404));
}

/// Everything except signing in. Devices use the routes in `api.rs`, which have keys of their own.
fn signed_in(route: &mut Router) {
    route.get("/account", account::show);
    route.put("/account/username", account::update_username);
    route.put("/account/password", account::update_password);
    route.post("/account/two-factor", two_factor::store);
    route.delete("/account/two-factor", two_factor::destroy);
    route.post("/account/two-factor/confirmation", two_factor::confirm);
    route.delete("/account/two-factor/setup", two_factor::cancel);
    route.post("/account/two-factor/recovery-codes", two_factor::replace_recovery_codes);

    route.get("/", devices::index);
    route.get("/devices/{device:friendly_id}/settings", device_settings::show);
    route.put("/devices/{device:friendly_id}/settings", device_settings::update);
    route.get("/devices/{device:friendly_id}/mirror", devices::mirror);
    route.delete("/devices/{device:friendly_id}", device_settings::destroy);
    route.put("/devices/{device:friendly_id}/name", device_settings::update_name);
    route.put("/devices/{device:friendly_id}/size", device_settings::update_size);
    route.get("/devices/{device:friendly_id}/status-bar", status_bars::show);
    route.put("/devices/{device:friendly_id}/status-bar", status_bars::update);
    // Drawing something runs its plugins, which can make requests...
    route
        .post("/devices/{device:friendly_id}/screen-previews", previews::screen)
        .middleware(Throttle::per_minute(120).bucket("previews"));
    route
        .post(
            "/devices/{device:friendly_id}/status-bar/previews",
            previews::status_bar,
        )
        .middleware(Throttle::per_minute(120).bucket("previews"));
    route.put("/devices/{device:friendly_id}/refresh-rate", refresh_rate::update);
    route.put("/devices/{device:friendly_id}/quiet-hours", quiet_hours::update);
    route.delete("/devices/{device:friendly_id}/quiet-hours", quiet_hours::destroy);

    route.put("/devices/{device:friendly_id}/smart-skip", smart_skip::update);

    route.get("/devices/{device:friendly_id}/timeline", timelines::show);
    route.get("/devices/{device:friendly_id}/logs", logs::index);
    route.get("/devices/{device:friendly_id}/playlist", playlists::show);
    route.post("/devices/{device:friendly_id}/playlist/copies", playlist_copies::store);
    route
        .prefix("/devices/{device:friendly_id}/playlist-items")
        .scope_bindings()
        .group(|route| {
            route.get("/create", playlist_items::create);
            route.post("/", playlist_items::store);
            route.get("/{playlist_item}/edit", playlist_items::edit);
            route.put("/{playlist_item}", playlist_items::update);
            route.delete("/{playlist_item}", playlist_items::destroy);
            route.put("/{playlist_item}/position", playlist_items::reposition);
            route.post("/{playlist_item}/refreshes", playlist_item_refreshes::store);
            route.put("/{playlist_item}/schedule", playlist_item_schedules::update);
            route.put("/{playlist_item}/visibility", playlist_item_visibility::update);
            route.post("/{playlist_item}/copies", playlist_item_copies::store);
            route.get("/{playlist_item}/preview", previews::item);
        });

    route.post("/devices/{device:friendly_id}/saved-playlists", saved_playlists::store);
    route.delete("/saved-playlists/{saved_playlist}", saved_playlists::destroy);
    route.post(
        "/devices/{device:friendly_id}/playlist/restorations",
        playlist_restorations::store,
    );
    route
        .prefix("/devices/{device:friendly_id}/playlist-switches")
        .scope_bindings()
        .group(|route| {
            route.post("/", playlist_switches::store);
            route.delete("/{playlist_switch}", playlist_switches::destroy);
        });

    route.get("/plugins", plugins::index);
    route.put("/plugins/{plugin}/approval", plugin_approvals::update);
    route.delete("/plugins/{plugin}/approval", plugin_approvals::destroy);

    route.get("/plugin-files/{*name}", plugins::download);
    route.get("/previews/{*plugin}", previews::show);

    route.get("/custom-plugins/create", custom_plugins::create);
    route.post("/custom-plugins", custom_plugins::store);
    // This runs the plugin, which can make requests...
    route
        .get("/custom-plugins/{plugin}/edit", custom_plugins::edit)
        .middleware(Throttle::per_minute(60).bucket("custom-plugins"));
    route.put("/custom-plugins/{plugin}", custom_plugins::update);
    route.delete("/custom-plugins/{plugin}", custom_plugins::destroy);

    // Both of these fetch from GitHub, so limit how fast...
    route
        .get("/installed-plugins/create", installed_plugins::create)
        .middleware(Throttle::per_minute(20).bucket("installed-plugins"));
    route
        .post("/installed-plugins", installed_plugins::store)
        .middleware(Throttle::per_minute(20).bucket("installed-plugins"));
    route.delete("/installed-plugins/{*name}", installed_plugins::destroy);
}
