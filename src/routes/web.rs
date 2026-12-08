use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{admin, site, ui};

pub fn routes(route: &mut Router) {
    route.get("/robots.txt", site::robots);
    route
        .get("/sitemap.xml", site::sitemap)
        .middleware(Throttle::per_minute(30));
    route.get("/llms.txt", site::llms).middleware(Throttle::per_minute(30));
    route
        .get("/llms-full.txt", site::llms_full)
        .middleware(Throttle::per_minute(30));
    route.get("/", site::home);
    route.get("/ui", ui::show);
    route.get("/admin", admin::show);
    route.get("/{record_type}/{slug}", site::record);
    route.get("/{slug}", site::page);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
