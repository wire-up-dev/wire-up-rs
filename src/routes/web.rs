use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{admin, site, ui};

pub fn routes(route: &mut Router) {
    route.get("/", site::home);
    route.get("/ui", ui::show);
    route.get("/admin", admin::show);
    route.get("/{record_type}/{slug}", site::record);
    route.get("/{slug}", site::page);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
