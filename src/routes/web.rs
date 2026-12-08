use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{admin, site, ui};
use crate::http::middleware::cache_public_pages;

pub fn routes(route: &mut Router) {
    route.get("/robots.txt", site::robots);
    route
        .get("/sitemap.xml", site::sitemap)
        .middleware(Throttle::per_minute(30));
    route.get("/llms.txt", site::llms).middleware(Throttle::per_minute(30));
    route
        .get("/llms-full.txt", site::llms_full)
        .middleware(Throttle::per_minute(30));
    route.get("/", site::home).middleware(cache_public_pages);
    route.get("/ui", ui::show);
    route.get("/admin", admin::show);
    route
        .get("/{record_type}/{slug}", site::record)
        .middleware(cache_public_pages);
    route.get("/{slug}", site::page).middleware(cache_public_pages);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
