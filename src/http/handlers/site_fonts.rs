use laravel::http::File;
use laravel::prelude::*;

use crate::services::site_fonts;

pub async fn show(Params((folder, name)): Params<(String, String)>) -> laravel::Result<Response> {
    let path = site_fonts::file(&folder, &name).ok_or_else(|| laravel::abort(404))?;

    Ok(File::new(path)
        .into_response()
        .with_header("content-type", "font/woff2")
        .with_header("cache-control", "public, max-age=31536000, immutable"))
}
