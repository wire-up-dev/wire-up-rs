use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::prelude::*;
use serde_json::Value;

use crate::blocks::{self, BlockOwner, SiteRequest};
use crate::localization;
use crate::models::behaviours::{Content, normalize_layout};
use crate::models::{HasPublishing, HasSlugs, HasTranslations, Page, Record, RecordType, User};
use crate::services::breadcrumbs::{self, Crumbable};
use crate::services::record_view;
use crate::services::site_settings::SiteSettings;
use crate::services::site_view::{self, CurrentRequest};

const INDEX_PER_PAGE: u64 = 12;

async fn current_request(auth: &Auth<User>, request: &Request) -> laravel::Result<CurrentRequest> {
    let path = localization::url(request.path()).await;

    Ok(CurrentRequest {
        url: format!("{}{}", request.origin(), path),
        path,
        full_url: request.full_url(),
        signed_in: auth.check().await?,
    })
}

fn site_request(request: &Request, current: &CurrentRequest) -> SiteRequest {
    SiteRequest {
        query: parse_query(request.uri().query().unwrap_or_default()),
        is_guest: !current.signed_in,
    }
}

pub fn parse_query(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(key), decode(value))
        })
        .collect()
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'+' => decoded.push(b' '),
            b'%' if index + 2 < bytes.len() => {
                match std::str::from_utf8(&bytes[index + 1..index + 3])
                    .ok()
                    .and_then(|hex| u8::from_str_radix(hex, 16).ok())
                {
                    Some(byte) => {
                        decoded.push(byte);
                        index += 2;
                    }
                    None => decoded.push(b'%'),
                }
            }
            byte => decoded.push(byte),
        }
        index += 1;
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

async fn render_page(page: Page, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let current = current_request(&auth, &request).await?;
    let site = site_view::build(page.resolved_layout(), &BTreeMap::new(), &current).await?;
    let content = blocks::page_content(BlockOwner::Page(&page), &site_request(&request, &current)).await?;

    Ok(view(
        "site.page",
        data! {
            site => site,
            title => page.translation("title").await?,
            description => page.translation("description").await?,
            content => content,
        },
    )
    .into_response())
}

pub async fn home(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let settings = SiteSettings::current().await?;
    let Some(home) = settings.home_page(true).await? else {
        return Err(laravel::abort(404));
    };
    let Some(page) = Page::query()
        .filter(Page::id.eq(home.id) & Page::published_in_locale(None).await?)
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    render_page(page, auth, request).await
}

pub async fn page(Params(slug): Params<String>, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let page = Page::query()
        .filter(Page::for_slug(&slug, None, "") & Page::published_in_locale(None).await?)
        .first()
        .await?;

    if let Some(page) = page {
        return render_page(page, auth, request).await;
    }

    let Some(record_type) = RecordType::query()
        .filter(RecordType::slug_prefix.eq(&slug) & RecordType::has_index_page.eq(true))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    record_index(record_type, auth, request).await
}

async fn record_index(record_type: RecordType, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let current = current_request(&auth, &request).await?;
    let site = site_view::build(normalize_layout(&Value::Null), &BTreeMap::new(), &current).await?;
    let records = Record::query()
        .filter(Record::record_type_id.eq(record_type.id) & Record::published_in_locale(None).await?)
        .order_by(Record::published_at.desc())
        .paginate(INDEX_PER_PAGE)
        .await?
        .with_query_string();
    let (cards, _) = record_view::cards(records.items(), true, false, &[]).await?;
    let mut pages = serde_json::to_value(records.map(|record| record.id))?;
    if let Some(pages) = pages.as_object_mut() {
        pages.remove("data");
    }

    Ok(view(
        "site.record-index",
        data! {
            site => site,
            title => record_type.display_name().await?,
            description => "",
            key => format!("index-{}", record_type.id),
            records => cards,
            pages => pages,
        },
    )
    .into_response())
}

pub async fn record(
    Params((prefix, slug)): Params<(String, String)>,
    auth: Auth<User>,
    request: Request,
) -> laravel::Result<Response> {
    let Some(record_type) = RecordType::query()
        .filter(RecordType::slug_prefix.eq(&prefix))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    if !record_type.has_detail_page {
        return Err(laravel::abort(404));
    }

    let Some(record) = Record::query()
        .filter(
            Record::record_type_id.eq(record_type.id)
                & Record::for_slug(&slug, None, &record_type.slug_prefix)
                & Record::published_in_locale(None).await?,
        )
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let current = current_request(&auth, &request).await?;
    let site = site_view::build(record.resolved_layout(), &BTreeMap::new(), &current).await?;
    let content = blocks::page_content(BlockOwner::Record(&record), &site_request(&request, &current)).await?;
    let trail = if record_type.breadcrumbs {
        breadcrumbs::trail(Crumbable::Record(&record), true, "").await?
    } else {
        Vec::new()
    };

    Ok(view(
        "site.record",
        data! {
            site => site,
            title => record.translation("title").await?,
            description => record.translation("description").await?,
            record => record_view::detail(&record, &record_type).await?,
            trail => trail,
            content => content,
        },
    )
    .into_response())
}
