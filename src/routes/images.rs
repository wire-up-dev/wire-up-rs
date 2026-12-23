use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{booking_site, images, share_images, site_fonts, stripe_webhook};
use crate::services::mail_frame;

pub fn routes(route: &mut Router) {
    route.get("/img/{options}/{*path}", images::show);
    route.get("/og/{type}/{id}/{file}", share_images::show);
    route.get("/site-fonts/{family}/{file}", site_fonts::show);
    route.get(mail_frame::WIRE_UP_LOGO_PATH, images::wire_up_mail_logo);
    route
        .get("/booking/feed/{file}", booking_site::feed)
        .middleware(Throttle::per_minute(30).bucket("booking-feed"));
    route.post("/stripe/webhook", stripe_webhook::handle);
}
