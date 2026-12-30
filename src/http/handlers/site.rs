use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::axum::http::StatusCode;
use laravel::prelude::*;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::blocks::{self, BlockOwner, PageContent, SiteRequest};
use crate::localization::{self, phrase};
use crate::models::behaviours::{Content, HasRevisions, HasSeo, normalize_layout};
use crate::models::{HasPublishing, HasSlugs, HasTranslations, Page, Record, RecordType, User};
use crate::services::breadcrumbs::{self, Crumbable};
use crate::services::content_markdown::{self, Subject};
use crate::services::editor_media;
use crate::services::feeds;
use crate::services::impersonation;
use crate::services::page_cache;
use crate::services::previews::{self, PageDraft, RecordDraft};
use crate::services::record_view;
use crate::services::seo::Seo;
use crate::services::shop;
use crate::services::site_settings::SiteSettings;
use crate::services::site_view::{self, CurrentRequest};
use crate::services::updates;

const INDEX_PER_PAGE: u64 = 12;

pub(crate) async fn current_request(auth: &Auth<User>, request: &Request) -> laravel::Result<CurrentRequest> {
    let path = localization::url(request.path()).await;

    let user = auth.user().await?;
    let impersonating = match &user {
        Some(user) if request.session().is_ok_and(impersonation::active) => Some(user.name.clone()),
        _ => None,
    };

    Ok(CurrentRequest {
        url: format!("{}{}", request.origin(), path),
        path,
        full_url: request.full_url(),
        signed_in: user.is_some(),
        impersonating,
        member: user.map(|user| (user.name, user.email)),
        cart_count: match request.session() {
            Ok(session) => shop::count(session).await?,
            Err(_) => 0,
        },
    })
}

fn site_request(request: &Request, current: &CurrentRequest) -> SiteRequest {
    SiteRequest {
        query: parse_query(request.uri().query().unwrap_or_default()),
        is_guest: !current.signed_in,
        member: current.member.clone(),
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

pub const PAGE_UNPUBLISHED: &str = "This page is not published";

pub const RECORD_UNREACHABLE: &str = "This content type has no detail pages, so visitors cannot reach this";

async fn record_unpublished(record_type: &RecordType) -> laravel::Result<String> {
    let name = localization::with_locale(&localization::default_locale(), record_type.item_name()).await?;

    Ok(format!("This {name} is not published"))
}

async fn is_privileged(auth: &Auth<User>, request: &Request) -> laravel::Result<bool> {
    if request.has_valid_signature() {
        return Ok(true);
    }

    match auth.user().await? {
        Some(user) => user.can_access_admin().await,
        None => Ok(false),
    }
}

async fn login_redirect(request: &Request) -> laravel::Result<Response> {
    let origin = request.origin();
    let path_and_query = request
        .uri()
        .path_and_query()
        .map_or_else(|| request.path().to_owned(), ToString::to_string);
    let intended = format!("{origin}{}", localization::url(&path_and_query).await);

    request.session()?.put("url.intended", intended);

    Ok(Redirect::to(format!("{origin}/login")).into_response())
}

pub async fn error_page(code: u16, current: &CurrentRequest) -> laravel::Result<Response> {
    let (title, message) = match code {
        403 => (
            phrase("Access denied"),
            phrase("You don’t have permission to view this page."),
        ),
        _ => (
            phrase("Page not found"),
            phrase("The page you are looking for doesn’t exist or has been moved."),
        ),
    };
    let mut site = site_view::build(normalize_layout(&Value::Null), &BTreeMap::new(), current).await?;
    site.footer = None;
    site.left_sidebars.clear();
    site.right_sidebars.clear();

    Ok(view(
        "site.error",
        data! {
            site => site,
            code => code,
            title => localization::t(title).await,
            message => localization::t(message).await,
        },
    )
    .into_response()
    .with_status(code))
}

pub async fn render_sample(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let current = current_request(&auth, &request).await?;
    let content = blocks::page_content(BlockOwner::Sample, &site_request(&request, &current)).await?;
    let site = site_view::build(normalize_layout(&Value::Null), &BTreeMap::new(), &current).await?;

    Ok(view("site.page", data! { site => site, content => content }).into_response())
}

pub async fn render_page(
    page: Page,
    notice: Option<String>,
    auth: Auth<User>,
    request: Request,
) -> laravel::Result<Response> {
    render(page, notice, None, auth, request).await
}

pub async fn render_draft(
    page: Page,
    draft: PageDraft,
    auth: Auth<User>,
    request: Request,
) -> laravel::Result<Response> {
    render(page, None, Some(draft), auth, request).await
}

pub const DRAFT_UNPUBLISHED: &str = "These changes are not published";

pub async fn draft(
    Params((kind, id)): Params<(String, i64)>,
    auth: Auth<User>,
    request: Request,
) -> laravel::Result<Response> {
    if !is_privileged(&auth, &request).await? {
        return Err(laravel::abort(404));
    }

    let response = match kind.as_str() {
        "page" => page_draft(id, auth, request).await?,
        "record" => record_draft(id, auth, request).await?,
        _ => return Err(laravel::abort(404)),
    };

    Ok(response
        .with_header("x-robots-tag", "noindex")
        .with_header("cache-control", "private, no-store"))
}

async fn page_draft(id: i64, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    if let Some(draft) = page.draft_row().await? {
        let draft = previews::saved_page_draft(&page, &draft);

        return render(page, Some(DRAFT_UNPUBLISHED.to_owned()), Some(draft), auth, request).await;
    }

    if !page.is_live_in_locale(None).await? {
        return render_page(page, Some(PAGE_UNPUBLISHED.to_owned()), auth, request).await;
    }

    let home = SiteSettings::current().await?.home_page(true).await?;
    let path = if home.is_some_and(|home| home.id == page.id) {
        "/".to_owned()
    } else {
        format!("/{}", page.slug().await?)
    };
    let target = format!("{}{}", request.origin(), localization::url(&path).await);

    Ok(Redirect::to(target).into_response())
}

async fn record_draft(id: i64, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let record = Record::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let record_type = RecordType::query().find_or_fail(record.record_type_id).await?;

    if let Some(draft) = record.draft_row().await? {
        let draft = previews::saved_record_draft(&record, &draft);
        let notice = Some(DRAFT_UNPUBLISHED.to_owned());

        return record_from_draft(record, record_type, notice, draft, auth, request).await;
    }

    if !record.is_live_in_locale(None).await? {
        let notice = record_unpublished(&record_type).await?;

        return render_record(record, record_type, Some(notice), None, auth, request).await;
    }

    if !record_type.has_detail_page {
        let notice = Some(RECORD_UNREACHABLE.to_owned());

        return render_record(record, record_type, notice, None, auth, request).await;
    }

    let target = format!("{}{}", request.origin(), record.url(&record_type).await?);

    Ok(Redirect::to(target).into_response())
}

async fn render(
    page: Page,
    notice: Option<String>,
    draft: Option<PageDraft>,
    auth: Auth<User>,
    request: Request,
) -> laravel::Result<Response> {
    if notice.is_some() || draft.is_some() {
        previews::without_tracking().await?;
    }

    let origin = request.origin();
    let current = current_request(&auth, &request).await?;
    let site_request = site_request(&request, &current);
    let content = match &draft {
        Some(draft) => blocks::page_content_from(BlockOwner::Page(&page), draft.blocks.clone(), &site_request).await?,
        None => blocks::page_content(BlockOwner::Page(&page), &site_request).await?,
    };

    if draft.is_none() && wants_markdown(&request) {
        if notice.is_some() {
            return Err(laravel::abort(404));
        }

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
    let layout = draft
        .as_ref()
        .map_or_else(|| page.resolved_layout(), |draft| normalize_layout(&draft.layout));
    let site = site_view::build(layout, &language_urls(&seo, subject).await?, &current).await?;
    let (title, description) = match draft {
        Some(draft) => (draft.title, draft.description),
        None => (page.translation("title").await?, page.translation("description").await?),
    };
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
            notice => notice,
        },
    )
    .into_response()
    .with_header("vary", "Accept"))
}

pub async fn home(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let privileged = is_privileged(&auth, &request).await?;
    let settings = SiteSettings::current().await?;
    let Some(home) = settings.home_page(!request.has_valid_signature()).await? else {
        return welcome(&auth, &settings).await;
    };

    if privileged {
        let notice = (!home.is_live_in_locale(None).await?).then(|| PAGE_UNPUBLISHED.to_owned());

        return render_page(home, notice, auth, request).await;
    }

    let Some(page) = Page::query()
        .filter(Page::id.eq(home.id) & Page::published_in_locale(None).await?)
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    render_page(page, None, auth, request).await
}

async fn welcome(auth: &Auth<User>, settings: &SiteSettings) -> laravel::Result<Response> {
    page_cache::skip();

    Ok(view(
        "site.welcome",
        data! {
            version => updates::current_version(),
            rust_version => updates::rust_version(),
            signed_in => auth.check().await?,
            favicon => settings.favicon_url("default").map(|favicon| favicon.url()),
        },
    )
    .into_response())
}

pub async fn page(Params(slug): Params<String>, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    if let Some(home) = SiteSettings::current().await?.home_page(true).await?
        && home.slug().await? == slug
    {
        let target = format!("{}{}", request.origin(), localization::url("/").await);

        return Ok(Redirect::to(target).status(301).into_response());
    }

    let privileged = is_privileged(&auth, &request).await?;
    let mut matching = Page::for_slug(&slug, None, "");
    if !privileged {
        matching &= Page::published_in_locale(None).await?;
    }

    if let Some(page) = Page::query().filter(matching).first().await? {
        if privileged {
            let notice = (!page.is_live_in_locale(None).await?).then(|| PAGE_UNPUBLISHED.to_owned());

            return render_page(page, notice, auth, request).await;
        }

        if page.is_members_only() && !wants_markdown(&request) && !auth.check().await? {
            return login_redirect(&request).await;
        }

        return render_page(page, None, auth, request).await;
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
    let seo = Seo::new(&origin).await?;
    let mut head = seo.head(None, &canonical(&current, &origin), &title, "", &[]).await?;
    head.feed = seo.feed(&record_type).await?;
    let records = Record::query()
        .filter(Record::record_type_id.eq(record_type.id) & Record::published_in_locale(None).await?)
        .order_by(Record::published_at.desc())
        .paginate(INDEX_PER_PAGE)
        .await?
        .with_query_string();
    let (cards, _) = record_view::cards(records.items(), true, false, &[]).await?;
    let mut pages = serde_json::to_value(records.map(|record| record.id))?;
    pages.as_object_mut().map(|pages| pages.remove("data"));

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

    let privileged = is_privileged(&auth, &request).await?;

    if !record_type.has_detail_page && !privileged {
        return Err(laravel::abort(404));
    }

    let mut matching =
        Record::record_type_id.eq(record_type.id) & Record::for_slug(&slug, None, &record_type.slug_prefix);
    if !privileged {
        matching &= Record::published_in_locale(None).await?;
    }

    let Some(record) = Record::query().filter(matching).first().await? else {
        return Err(laravel::abort(404));
    };

    let notice = if !record_type.has_detail_page {
        Some(RECORD_UNREACHABLE.to_owned())
    } else if privileged && !record.is_live_in_locale(None).await? {
        Some(record_unpublished(&record_type).await?)
    } else {
        None
    };

    if !privileged && record.is_members_only() && !wants_markdown(&request) && !auth.check().await? {
        return login_redirect(&request).await;
    }

    render_record(record, record_type, notice, None, auth, request).await
}

pub async fn render_record_draft(
    record: Record,
    record_type: RecordType,
    draft: RecordDraft,
    auth: Auth<User>,
    request: Request,
) -> laravel::Result<Response> {
    record_from_draft(record, record_type, None, draft, auth, request).await
}

async fn record_from_draft(
    mut record: Record,
    record_type: RecordType,
    notice: Option<String>,
    draft: RecordDraft,
    auth: Auth<User>,
    request: Request,
) -> laravel::Result<Response> {
    record.data = Some(draft.data.clone());
    record.load(Record::translations).await?;
    for (key, text) in [("title", &draft.title), ("description", &draft.description)] {
        let rows = &mut record.translations;
        let index = rows
            .iter()
            .position(|row| row.key == key && row.locale == draft.locale)
            .or_else(|| rows.iter().position(|row| row.key == key));
        if let Some(row) = index.map(|index| &mut rows[index]) {
            row.locale.clone_from(&draft.locale);
            row.body = Some(text.clone());
        }
    }

    if let Some(media) = &draft.media {
        editor_media::preview_media(&record, media);
    }

    render_record(record, record_type, notice, Some(draft), auth, request).await
}

async fn render_record(
    record: Record,
    record_type: RecordType,
    notice: Option<String>,
    draft: Option<RecordDraft>,
    auth: Auth<User>,
    request: Request,
) -> laravel::Result<Response> {
    if notice.is_some() || draft.is_some() {
        previews::without_tracking().await?;
    }

    let origin = request.origin();
    let current = current_request(&auth, &request).await?;
    let site_request = site_request(&request, &current);
    let content = match &draft {
        Some(draft) => {
            blocks::page_content_from(BlockOwner::Record(&record), draft.blocks.clone(), &site_request).await?
        }
        None => blocks::page_content(BlockOwner::Record(&record), &site_request).await?,
    };

    if draft.is_none() && wants_markdown(&request) {
        if notice.is_some() {
            return Err(laravel::abort(404));
        }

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
    let layout = draft
        .as_ref()
        .map_or_else(|| record.resolved_layout(), |draft| normalize_layout(&draft.layout));
    let site = site_view::build(layout, &language_urls(&seo, subject).await?, &current).await?;
    let (title, description) = match draft {
        Some(draft) => (draft.title, draft.description),
        None => (
            record.translation("title").await?,
            record.translation("description").await?,
        ),
    };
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
            in_cart => request.session().map_or(0, |session| shop::quantity_of(session, record.id)),
            trail => trail,
            content => content,
            notice => notice,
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
    let origin = request.origin();
    let body =
        page_cache::remember_for_content(&format!("seo:sitemap:{}", localization::current_locale()), async || {
            Seo::new(&origin).await?.sitemap_xml().await
        })
        .await?;

    Ok(text_response(body, "application/xml; charset=UTF-8"))
}

pub async fn feed(Params(prefix): Params<String>, request: Request) -> laravel::Result<Response> {
    let record_type = RecordType::query()
        .filter(RecordType::slug_prefix.eq(&prefix))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let seo = Seo::new(&request.origin()).await?;
    if seo.feed(&record_type).await?.is_none() {
        return Err(laravel::abort(404));
    }
    let key = format!("feed:{}:{}", record_type.id, localization::current_locale());
    let body = page_cache::remember_for_content(&key, async || {
        Ok(feeds::render(&seo, &record_type).await?.unwrap_or_default())
    })
    .await?;
    let etag = hex::encode(Sha256::digest(&body));

    if request
        .header("if-none-match")
        .is_some_and(|known| known.contains(&etag))
    {
        return Ok(StatusCode::NOT_MODIFIED.into_response());
    }

    Ok(text_response(body, "application/rss+xml; charset=UTF-8").with_header("etag", format!("\"{etag}\"")))
}

pub async fn llms(request: Request) -> laravel::Result<Response> {
    let origin = request.origin();
    let body = page_cache::remember_for_content("seo:llms", async || Seo::new(&origin).await?.llms_txt().await).await?;

    Ok(text_response(body, "text/plain; charset=UTF-8"))
}

pub async fn llms_full(request: Request) -> laravel::Result<Response> {
    let origin = request.origin();
    let body =
        page_cache::remember_for_content("seo:llms-full", async || Seo::new(&origin).await?.llms_full_txt().await)
            .await?;

    Ok(text_response(body, "text/plain; charset=UTF-8"))
}
