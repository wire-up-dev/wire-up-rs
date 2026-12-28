use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::models::{Page, Record};
use crate::services::breadcrumbs::Crumbable;
use crate::services::share_images;

const REQUESTS_PER_MINUTE: u32 = 60;

pub async fn show(
    Params((kind, id, file)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    if rate_limit::attempt(
        &format!("og:{}", request.ip_network()),
        Limit::per_minute(REQUESTS_PER_MINUTE),
    )
    .await?
    .is_err()
    {
        return Err(laravel::abort(429));
    }

    let id: i64 = id.parse().map_err(|_| laravel::abort(404))?;
    let locale = file
        .strip_suffix(".png")
        .filter(|locale| {
            !locale.is_empty()
                && locale
                    .chars()
                    .all(|character| character.is_ascii_alphabetic() || matches!(character, '_' | '-'))
        })
        .ok_or_else(|| laravel::abort(404))?;

    let path = match kind.as_str() {
        "page" => {
            let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
            shareable_file(Crumbable::Page(&page), locale).await?
        }
        "record" => {
            let record = Record::find(id).await?.ok_or_else(|| laravel::abort(404))?;
            shareable_file(Crumbable::Record(&record), locale).await?
        }
        _ => None,
    }
    .ok_or_else(|| laravel::abort(404))?;

    let bytes = tokio::fs::read(path).await?;

    Ok(bytes
        .into_response()
        .with_header("content-type", "image/png")
        .with_header("cache-control", "public, max-age=604800, s-maxage=604800"))
}

async fn shareable_file(content: Crumbable<'_>, locale: &str) -> laravel::Result<Option<std::path::PathBuf>> {
    if !share_images::is_shareable(content, locale).await? {
        return Ok(None);
    }

    share_images::file(content, locale).await
}
