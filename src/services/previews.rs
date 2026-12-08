use laravel::prelude::*;
use laravel::url::temporary_signed_route;

use crate::http::handlers::site;
use crate::localization;
use crate::models::behaviours::HasSlugs;
use crate::models::{Page, Record, RecordType};
use crate::services::site_settings::SiteSettings;

pub const PREVIEW_DAYS: i64 = 7;

pub async fn page_preview_url(page: &Page, locale: Option<&str>) -> laravel::Result<String> {
    let locale = locale.map_or_else(localization::current_locale, str::to_owned);
    let home = SiteSettings::current().await?.home_page(false).await?;
    let url = if home.is_some_and(|home| home.id == page.id) {
        temporary_signed_route(site::home, PREVIEW_DAYS.days(), ())?
    } else {
        temporary_signed_route(site::page, PREVIEW_DAYS.days(), page.slug_in(&locale).await?)?
    };

    Ok(localization::localized_url(&url, &locale).await)
}

pub async fn record_preview_url(record: &Record, locale: Option<&str>) -> laravel::Result<String> {
    let locale = locale.map_or_else(localization::current_locale, str::to_owned);
    let prefix = RecordType::query()
        .find_or_fail(record.record_type_id)
        .await?
        .slug_prefix;
    let url = temporary_signed_route(
        site::record,
        PREVIEW_DAYS.days(),
        (prefix, record.slug_in(&locale).await?),
    )?;

    Ok(localization::localized_url(&url, &locale).await)
}
