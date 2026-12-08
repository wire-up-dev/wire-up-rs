use laravel::http::{Method, Next, middleware};
use laravel::prelude::*;

use crate::services::redirects;

#[middleware]
pub async fn serve_redirects(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.path().to_owned();

    if method == Method::GET || method == Method::HEAD {
        let found = redirects::match_request(&request.origin(), &path, request.uri().query()).await;

        if let Ok(Some(found)) = found {
            redirects::record_hit(found.id).await.ok();

            let status = if (300..400).contains(&found.status) {
                found.status
            } else {
                301
            };

            return Redirect::to(found.url).status(status).into_response();
        }
    }

    let referrer = request.header("referer").map(str::to_owned);
    let response = next.run(request).await;

    if method == Method::GET && response.status() == 404 {
        redirects::record_not_found(&path, referrer.as_deref()).await.ok();
    }

    response
}
