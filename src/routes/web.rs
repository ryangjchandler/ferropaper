use laravel::prelude::*;

use crate::http::handlers::devices;

pub fn routes(route: &mut Router) {
    route.get("/", devices::index);

    route.fallback(async || laravel::abort(404));
}
