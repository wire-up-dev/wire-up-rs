use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{admin, ui, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/ui", ui::show);
    route.get("/admin", admin::show);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
