use laravel::prelude::*;

use crate::http::handlers::images;

pub fn routes(route: &mut Router) {
    route.get("/img/{options}/{*path}", images::show);
}
