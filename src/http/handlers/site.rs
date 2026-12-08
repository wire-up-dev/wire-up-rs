use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::prelude::*;
use serde_json::Value;

use crate::blocks::{self, BlockOwner, PageContent, SiteRequest};
use crate::localization;
use crate::models::behaviours::{Content, HasSeo, normalize_layout};
use crate::models::{HasPublishing, HasSlugs, HasTranslations, Page, Record, RecordType, User};
use crate::services::breadcrumbs::{self, Crumbable};
use crate::services::content_markdown::{self, Subject};
use crate::services::record_view;
use crate::services::seo::Seo;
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

fn canonical(current: &CurrentRequest, origin: &str) -> String {
    if current.path == "/" {
        origin.to_owned()
    } else {
        current.url.clone()
    }
}

pub fn prefers_markdown(accept: Option<&str>) -> bool {
    let mut accepted: Vec<(usize, f32, String)> = accept
        .unwrap_or_default()
        .split(',')
        .enumerate()
        .filter_map(|(index, part)| {
            let mut pieces = part.split(';');
            let media = pieces.next()?.trim().to_ascii_lowercase();
            let quality = pieces
                .filter_map(|piece| piece.trim().strip_prefix("q="))
                .find_map(|quality| quality.trim().parse::<f32>().ok())
                .unwrap_or(1.0);
            (!media.is_empty()).then_some((index, quality, media))
        })
        .collect();
    accepted.sort_by(|left, right| right.1.total_cmp(&left.1).then(left.0.cmp(&right.0)));

    for (_, _, media) in accepted {
        if media == "*/*" || media == "*" {
            return false;
        }
        for candidate in ["text/html", "text/markdown"] {
            if media == candidate || media == "text/*" {
                return candidate == "text/markdown";
            }
        }
    }

    false
}

fn wants_markdown(request: &Request) -> bool {
    matches!(request.method().as_str(), "GET" | "HEAD") && prefers_markdown(request.header("accept"))
}

fn markdown_response(body: String) -> Response {
    body.into_response()
        .with_header("content-type", "text/markdown; charset=UTF-8")
        .with_header("vary", "Accept")
}

async fn markdown_for(
    subject: Subject<'_>,
    members_only: bool,
    current: &CurrentRequest,
    content: &PageContent,
    origin: &str,
) -> laravel::Result<Response> {
    if members_only && !current.signed_in {
        return Err(laravel::abort(404));
    }

    Ok(markdown_response(
        content_markdown::render(subject, &content.blocks, origin).await?,
    ))
}

async fn language_urls(seo: &Seo, content: Option<Crumbable<'_>>) -> laravel::Result<BTreeMap<String, String>> {
    Ok(seo.hreflang_alternates(content).await?.into_iter().collect())
}

async fn render_page(page: Page, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let origin = request.origin();
    let current = current_request(&auth, &request).await?;
    let content = blocks::page_content(BlockOwner::Page(&page), &site_request(&request, &current)).await?;

    if wants_markdown(&request) {
        return markdown_for(
            Subject::Page(&page),
            page.is_members_only(),
            &current,
            &content,
            &origin,
        )
        .await;
    }

    let seo = Seo::new(&origin).await?;
    let subject = Some(Crumbable::Page(&page));
    let site = site_view::build(page.resolved_layout(), &language_urls(&seo, subject).await?, &current).await?;
    let title = page.translation("title").await?;
    let description = page.translation("description").await?;
    let head = seo
        .head(
            subject,
            &canonical(&current, &origin),
            &title,
            &description,
            &content.blocks,
        )
        .await?;

    Ok(view(
        "site.page",
        data! {
            site => site,
            title => title,
            description => description,
            seo => head,
            content => content,
        },
    )
    .into_response()
    .with_header("vary", "Accept"))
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
    if let Some(home) = SiteSettings::current().await?.home_page(true).await?
        && home.slug().await? == slug
    {
        let target = format!("{}{}", request.origin(), localization::url("/").await);

        return Ok(Redirect::to(target).status(301).into_response());
    }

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
    if wants_markdown(&request) {
        return Err(laravel::abort(404));
    }

    let origin = request.origin();
    let current = current_request(&auth, &request).await?;
    let site = site_view::build(normalize_layout(&Value::Null), &BTreeMap::new(), &current).await?;
    let title = record_type.display_name().await?;
    let head = Seo::new(&origin)
        .await?
        .head(None, &canonical(&current, &origin), &title, "", &[])
        .await?;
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
            title => title,
            description => "",
            seo => head,
            key => format!("index-{}", record_type.id),
            records => cards,
            pages => pages,
        },
    )
    .into_response()
    .with_header("vary", "Accept"))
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

    let origin = request.origin();
    let current = current_request(&auth, &request).await?;
    let content = blocks::page_content(BlockOwner::Record(&record), &site_request(&request, &current)).await?;

    if wants_markdown(&request) {
        return markdown_for(
            Subject::Record(&record, &record_type),
            record.is_members_only(),
            &current,
            &content,
            &origin,
        )
        .await;
    }

    let seo = Seo::new(&origin).await?;
    let subject = Some(Crumbable::Record(&record));
    let site = site_view::build(record.resolved_layout(), &language_urls(&seo, subject).await?, &current).await?;
    let title = record.translation("title").await?;
    let description = record.translation("description").await?;
    let head = seo
        .head(
            subject,
            &canonical(&current, &origin),
            &title,
            &description,
            &content.blocks,
        )
        .await?;
    let trail = if record_type.breadcrumbs {
        breadcrumbs::trail(Crumbable::Record(&record), true, "").await?
    } else {
        Vec::new()
    };

    Ok(view(
        "site.record",
        data! {
            site => site,
            title => title,
            description => description,
            seo => head,
            record => record_view::detail(&record, &record_type).await?,
            trail => trail,
            content => content,
        },
    )
    .into_response()
    .with_header("vary", "Accept"))
}

fn text_response(body: String, content_type: &'static str) -> Response {
    body.into_response().with_header("content-type", content_type)
}

pub async fn robots(request: Request) -> laravel::Result<Response> {
    let body = if SiteSettings::current().await?.noindex() {
        "User-agent: *\nDisallow: /\n".to_owned()
    } else {
        format!(
            "User-agent: *\nDisallow:\n\nSitemap: {}/sitemap.xml\n",
            request.origin()
        )
    };

    Ok(text_response(body, "text/plain; charset=UTF-8"))
}

pub async fn sitemap(request: Request) -> laravel::Result<Response> {
    let body = Seo::new(&request.origin()).await?.sitemap_xml().await?;

    Ok(text_response(body, "application/xml; charset=UTF-8"))
}

pub async fn llms(request: Request) -> laravel::Result<Response> {
    let body = Seo::new(&request.origin()).await?.llms_txt().await?;

    Ok(text_response(body, "text/plain; charset=UTF-8"))
}

pub async fn llms_full(request: Request) -> laravel::Result<Response> {
    let body = Seo::new(&request.origin()).await?.llms_full_txt().await?;

    Ok(text_response(body, "text/plain; charset=UTF-8"))
}
