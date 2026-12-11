use std::path::PathBuf;

use laravel::http::{File, Method, Next, middleware};
use laravel::prelude::*;

#[middleware]
pub async fn serve_public_files(request: Request, next: Next) -> Response {
    match public_file(&request) {
        Some(path) => File::new(path).into_response(),
        None => next.run(request).await,
    }
}

fn public_file(request: &Request) -> Option<PathBuf> {
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return None;
    }

    let relative = request.path().trim_start_matches('/');
    let name = relative.rsplit('/').next()?;
    if !name.contains('.')
        || relative
            .split('/')
            .any(|segment| segment.is_empty() || segment.starts_with('.'))
    {
        return None;
    }

    let path = laravel::config().app.public_path(relative);

    path.is_file().then_some(path)
}
