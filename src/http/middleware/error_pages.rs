use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::http::handlers::site;
use crate::localization;
use crate::services::site_view::CurrentRequest;

#[middleware]
pub async fn themed_errors(request: Request, next: Next) -> Response {
    if request.expects_json() || request.header("x-inertia").is_some() {
        return next.run(request).await;
    }

    let origin = request.origin();
    let path = request.path().to_owned();
    let full_url = request.full_url();
    let signed_in = request.authenticated().await.unwrap_or(false);
    let response = next.run(request).await;
    let code = response.status().as_u16();
    let is_html = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/html"));

    if !matches!(code, 403 | 404) || !is_html {
        return response;
    }

    let path = localization::url(&path).await;
    let current = CurrentRequest {
        url: format!("{origin}{path}"),
        path,
        full_url,
        signed_in,
        impersonating: None,
        member: None,
        cart_count: 0,
    };

    match site::error_page(code, &current).await {
        Ok(mut page) => {
            for (name, value) in response.headers() {
                if name != "content-type" && name != "content-length" {
                    page.headers_mut().insert(name.clone(), value.clone());
                }
            }

            page
        }
        Err(_) => response,
    }
}
