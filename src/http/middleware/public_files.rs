use laravel::http::{File, Method, Next, middleware};
use laravel::prelude::*;

use crate::services::default_files;

const BUILT_ASSETS: &str = "/build/assets/";

#[middleware]
pub async fn serve_public_files(request: Request, next: Next) -> Response {
    let Some(relative) = public_name(&request) else {
        return next.run(request).await;
    };

    let path = laravel::config().app.public_path(relative);
    if path.is_file() {
        let response = File::new(path).into_response();

        return if request.path().starts_with(BUILT_ASSETS) {
            response.with_header("cache-control", "public, max-age=31536000, immutable")
        } else {
            response
        };
    }

    match default_files::find(relative) {
        Some((content_type, bytes)) => bytes
            .into_response()
            .with_header("content-type", content_type)
            .with_header("cache-control", "public, max-age=86400"),
        None => next.run(request).await,
    }
}

fn public_name(request: &Request) -> Option<&str> {
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return None;
    }

    let relative = request.path().trim_start_matches('/');
    let name = relative.rsplit('/').next()?;

    (name.contains('.')
        && !relative
            .split('/')
            .any(|segment| segment.is_empty() || segment.starts_with('.')))
    .then_some(relative)
}
