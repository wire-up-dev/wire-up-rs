use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{booking_site, images, share_images};

pub fn routes(route: &mut Router) {
    route.get("/img/{options}/{*path}", images::show);
    route.get("/og/{type}/{id}/{file}", share_images::show);
    route
        .get("/booking/feed/{file}", booking_site::feed)
        .middleware(Throttle::per_minute(30).bucket("booking-feed"));
}
