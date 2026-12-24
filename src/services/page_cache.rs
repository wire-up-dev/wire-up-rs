use laravel::axum::body::{Body, to_bytes};
use laravel::cache;
use laravel::context;
use laravel::db::Builder;
use laravel::http::Method;
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::http::handlers::site::{parse_query, prefers_markdown};
use crate::localization;
use crate::models::behaviours::{HasPublishing, UNPUBLISH_AT, unpublish_text};
use crate::models::{ContentStatus, Page, Record};
use crate::services::site_forms;
use crate::services::site_settings::SiteSettings;

pub const VERSION_KEY: &str = "page-cache:version";

pub const MAX_PAGE: u32 = 50;

pub const TTL: i64 = 3600;

const SKIP_KEY: &str = "page-cache.skipped";

const CSRF_PLACEHOLDER: &str = "__page_cache_csrf_token__";

const STARTED_PLACEHOLDER: &str = "__page_cache_form_started__";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    version: i64,
    build: String,
    body: String,
    r#type: String,
    vary: Option<String>,
}

pub async fn version() -> laravel::Result<i64> {
    cache::increment_or_add(VERSION_KEY, 0, 3650.days()).await
}

pub async fn flush() -> laravel::Result<()> {
    cache::increment_or_add(VERSION_KEY, 1, 3650.days()).await?;

    Ok(())
}

pub fn skip() {
    context::add_hidden(SKIP_KEY, true);
}

fn skipped() -> bool {
    context::get_hidden::<bool>(SKIP_KEY).unwrap_or(false)
}

pub async fn enabled() -> laravel::Result<bool> {
    Ok(SiteSettings::current().await?.caches_pages())
}

pub async fn remember_for_content<F, Fut>(key: &str, build: F) -> laravel::Result<String>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<String>>,
{
    let key = format!("{key}:{}", version().await?);

    if let Ok(Some(body)) = cache::get::<String>(&key).await {
        return Ok(body);
    }

    let body = build().await?;
    cache::put(&key, &body, ttl().await?.seconds()).await.ok();

    Ok(body)
}

pub fn has_cacheable_query(query: Option<&str>) -> bool {
    let mut page = "1".to_owned();

    for (key, value) in parse_query(query.unwrap_or_default()) {
        if key != "page" {
            return false;
        }
        page = value;
    }

    !page.is_empty()
        && page.bytes().all(|byte| byte.is_ascii_digit())
        && page.parse::<u32>().is_ok_and(|page| (1..=MAX_PAGE).contains(&page))
}

pub async fn cacheable(request: &Request) -> laravel::Result<bool> {
    if request.method() != Method::GET || !has_cacheable_query(request.uri().query()) || !enabled().await? {
        return Ok(false);
    }

    if request.authenticated().await? {
        return Ok(false);
    }

    let session = request.session()?;
    let filled = |key: &str| {
        session
            .get::<serde_json::Value>(key)
            .is_some_and(|value| crate::models::behaviours::truthy(&value))
    };

    Ok(!filled("cart") && !filled("_flash.old") && !filled("_flash.new") && !session.has("errors"))
}

pub async fn key(request: &Request) -> String {
    let page = parse_query(request.uri().query().unwrap_or_default())
        .into_iter()
        .rfind(|(key, _)| key == "page")
        .map_or_else(|| "1".to_owned(), |(_, value)| value);
    let format = if prefers_markdown(request.header("accept")) {
        "markdown"
    } else {
        "html"
    };
    let parts = [
        request.origin(),
        localization::url(request.path()).await,
        page,
        format.to_owned(),
    ];

    format!("page-cache:{}", hex::encode(Sha256::digest(parts.join("|"))))
}

pub async fn get(key: &str) -> laravel::Result<Option<Response>> {
    let Ok(Some(entry)) = cache::get::<Entry>(key).await else {
        return Ok(None);
    };

    if entry.version != version().await? || entry.build != build() {
        return Ok(None);
    }

    let body = match laravel::session::csrf_token() {
        Ok(token) => entry.body.replace(CSRF_PLACEHOLDER, &token),
        Err(_) => entry.body,
    };
    let body = if body.contains(STARTED_PLACEHOLDER) {
        body.replace(STARTED_PLACEHOLDER, &site_forms::page_started_token())
    } else {
        body
    };
    let mut response = body
        .into_response()
        .with_header("content-type", entry.r#type)
        .with_header("x-page-cache", "hit");
    if let Some(vary) = entry.vary {
        response = response.with_header("vary", vary);
    }

    Ok(Some(response))
}

pub async fn put(key: &str, response: Response) -> Response {
    if skipped() || response.status().as_u16() != 200 {
        return response;
    }

    let (parts, body) = response.into_http().into_parts();
    let Ok(bytes) = to_bytes(body, usize::MAX).await else {
        return Response::from_http(laravel::axum::http::Response::from_parts(parts, Body::empty()));
    };
    let header = |name: &str| {
        parts
            .headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };

    if let Ok(body) = std::str::from_utf8(&bytes)
        && !body.is_empty()
        && let Ok(version) = version().await
    {
        let body = match laravel::session::csrf_token() {
            Ok(token) if !token.is_empty() => body.replace(&token, CSRF_PLACEHOLDER),
            _ => body.to_owned(),
        };
        let body = match site_forms::rendered_started_token() {
            Some(started) => body.replace(&started, STARTED_PLACEHOLDER),
            None => body,
        };
        let entry = Entry {
            version,
            build: build(),
            body,
            r#type: header("content-type").unwrap_or_else(|| "text/html; charset=UTF-8".to_owned()),
            vary: header("vary"),
        };

        if let Ok(ttl) = ttl().await {
            cache::put(key, &entry, ttl.seconds()).await.ok();
        }
    }

    Response::from_http(laravel::axum::http::Response::from_parts(parts, Body::from(bytes)))
}

fn build() -> String {
    let manifest = laravel::config().app.public_path("build/manifest.json");
    let modified = std::fs::metadata(manifest)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs().to_string())
        .unwrap_or_default();

    format!("{}|{modified}", env!("CARGO_PKG_VERSION"))
}

async fn next_end<C: HasPublishing>(query: Builder<C>, now: Timestamp) -> laravel::Result<Option<Timestamp>> {
    let end = || C::metadata_column().path(UNPUBLISH_AT);
    let next = query
        .filter(C::status_column().eq(ContentStatus::Published) & end().gt(unpublish_text(now)))
        .order_by(end())
        .first()
        .await?;

    Ok(next.and_then(|content| content.unpublish_at()))
}

async fn ttl() -> laravel::Result<i64> {
    let now = laravel::now().timestamp();
    let next_page = Page::query()
        .filter(Page::status.eq(ContentStatus::Published) & Page::published_at.gt(Some(now)))
        .order_by(Page::published_at)
        .first()
        .await?
        .and_then(|page| page.published_at);
    let next_record = Record::query()
        .filter(Record::status.eq(ContentStatus::Published) & Record::published_at.gt(Some(now)))
        .order_by(Record::published_at)
        .first()
        .await?
        .and_then(|record| record.published_at);

    let next_ends = [
        next_end(Page::query(), now).await?,
        next_end(Record::query(), now).await?,
    ];

    Ok(
        match next_page
            .into_iter()
            .chain(next_record)
            .chain(next_ends.into_iter().flatten())
            .min()
        {
            Some(next) => seconds_until(now, next).clamp(1, TTL),
            None => TTL,
        },
    )
}

fn seconds_until(now: Timestamp, next: Timestamp) -> i64 {
    next.as_second() - now.as_second()
}
