use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::services::page_cache;

#[middleware]
pub async fn cache_public_pages(request: Request, next: Next) -> Response {
    if !page_cache::cacheable(&request).await.unwrap_or(false) {
        return next.run(request).await;
    }

    let key = page_cache::key(&request).await;

    if let Ok(Some(hit)) = page_cache::get(&key).await {
        return hit;
    }

    let response = next.run(request).await;

    page_cache::put(&key, response)
        .await
        .with_header("x-page-cache", "miss")
}
