use laravel::prelude::*;

use crate::http::handlers::{images, share_images};

pub fn routes(route: &mut Router) {
    route.get("/img/{options}/{*path}", images::show);
    route.get("/og/{type}/{id}/{file}", share_images::show);
}
