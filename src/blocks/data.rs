use laravel::pagination::Paginator;
use serde_json::{Map, Value, json};

use super::BlockType;
use super::template::{plain_text, urlencode};
use super::view::{BlockOwner, SiteRequest, scalar_string};
use crate::localization;
use crate::models::RecordType;
use crate::models::behaviours::truthy;
use crate::services::breadcrumbs::{self, Crumbable};
use crate::services::record_collection_query::{self, content_int};
use crate::services::record_neighbour_query;
use crate::services::record_view;
use crate::services::site_search_query;

const MAX_LOADED_PAGES: u64 = 20;
const SEARCH_PAGE_SIZE: u64 = 24;

pub async fn resolve(
    block_type: Option<BlockType>,
    content: &Value,
    block_id: i64,
    owner: BlockOwner<'_>,
    request: &SiteRequest,
) -> laravel::Result<Value> {
    match block_type {
        Some(BlockType::Collection) => collection(content, block_id, owner, request).await,
        Some(BlockType::Search) => search(content, block_id, request).await,
        Some(BlockType::Breadcrumb) => breadcrumb(content, owner).await,
        Some(BlockType::RecordNav) => record_nav(content, owner).await,
        Some(BlockType::ContactForm) => {
            let settings = crate::services::site_settings::SiteSettings::current().await?;
            Ok(crate::services::site_forms::contact_data(block_id, content, &settings).await)
        }
        Some(BlockType::Newsletter) => {
            let settings = crate::services::site_settings::SiteSettings::current().await?;
            Ok(crate::services::site_forms::newsletter_data(block_id, content, &settings).await)
        }
        Some(BlockType::Booking) => {
            crate::services::booking_block::data(block_id, content, request.member.as_ref()).await
        }
        _ => Ok(Value::Null),
    }
}

fn flag(content: &Value, key: &str, default: bool) -> bool {
    match content.get(key) {
        None | Some(Value::Null) => default,
        Some(value) => truthy(value),
    }
}

fn localized(content: &Value, field: &str) -> String {
    let value = content.get(field);
    let pick = |locale: String| {
        value
            .and_then(|value| value.get(locale))
            .filter(|value| !value.is_null())
    };

    pick(localization::current_locale())
        .or_else(|| pick(localization::default_locale()))
        .map(scalar_string)
        .unwrap_or_default()
}

async fn collection(
    content: &Value,
    block_id: i64,
    owner: BlockOwner<'_>,
    request: &SiteRequest,
) -> laravel::Result<Value> {
    let current = match owner {
        BlockOwner::Record(record) => Some(record),
        BlockOwner::Page(_) | BlockOwner::Sample => None,
    };
    let layout = content
        .get("layout")
        .and_then(Value::as_str)
        .filter(|layout| matches!(*layout, "list" | "carousel"))
        .unwrap_or("grid");
    let pagination = content
        .get("pagination")
        .and_then(Value::as_str)
        .filter(|mode| matches!(*mode, "paged" | "infinite"))
        .unwrap_or("none");
    let paginated = layout != "carousel" && pagination != "none";
    let show_image = flag(content, "showImage", true);
    let field_keys: Vec<String> = match content.get("fields") {
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        Some(Value::Object(items)) => items.values().filter_map(Value::as_str).map(str::to_owned).collect(),
        Some(Value::String(key)) => vec![key.clone()],
        _ => Vec::new(),
    };

    if !paginated {
        let records = record_collection_query::resolve(content, current).await?;
        let (cards, _) = record_view::cards(&records, show_image, layout == "list", &field_keys).await?;

        return Ok(json!({ "key": block_id, "records": cards, "paginated": false }));
    }

    let per_page = content_int(content, "perPage").unwrap_or(6).clamp(1, 48).unsigned_abs();
    let page = request
        .param("page")
        .and_then(|page| page.parse::<u64>().ok())
        .unwrap_or(1)
        .clamp(
            1,
            if pagination == "infinite" {
                MAX_LOADED_PAGES
            } else {
                u64::from(u32::MAX)
            },
        );
    let paginator = record_collection_query::paginate(content, per_page, page, current).await?;
    let (cards, _) = record_view::cards(paginator.items(), show_image, layout == "list", &field_keys).await?;
    let mut pages = serde_json::to_value(paginator.map(|record| record.id))?;
    if let Some(pages) = pages.as_object_mut() {
        pages.remove("data");
        if pagination == "infinite" && page >= MAX_LOADED_PAGES {
            pages.insert("next_page_url".to_owned(), Value::Null);
        }
    }

    Ok(json!({
        "key": block_id,
        "records": cards,
        "paginated": true,
        "mode": pagination,
        "pages": pages,
    }))
}

async fn search(content: &Value, block_id: i64, request: &SiteRequest) -> laravel::Result<Value> {
    let term: String = request
        .param("search")
        .unwrap_or_default()
        .trim()
        .chars()
        .take(100)
        .collect();
    if term.is_empty() {
        return Ok(json!({ "term": "", "groups": [] }));
    }

    let sources = site_search_query::sources_from(content);
    let per_type = content_int(content, "perType").unwrap_or(4).clamp(1, 24);
    let labels = content
        .get("labels")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let locale = localization::current_locale();

    let opened = request
        .param("in")
        .filter(|key| sources.iter().any(|source| source.trim() == *key));
    let page = request
        .param("page")
        .and_then(|page| page.parse::<u64>().ok())
        .unwrap_or(1);
    let found = match opened {
        Some(source) => site_search_query::search_source(&term, source, page, SEARCH_PAGE_SIZE, request.is_guest)
            .await?
            .into_iter()
            .collect(),
        None => site_search_query::search(&term, &sources, per_type, request.is_guest).await?,
    };
    let query = urlencode(&term);
    let mut pages = Value::Null;
    if opened.is_some()
        && let Some(group) = found.first()
        && group.total > SEARCH_PAGE_SIZE
    {
        let shown = vec![(); group.results.len()];
        pages =
            serde_json::to_value(Paginator::new(shown, group.total, SEARCH_PAGE_SIZE, group.page).with_query_string())?;
    }

    let groups: Vec<Value> = found
        .into_iter()
        .map(|group| {
            let custom = labels
                .get(&group.key)
                .and_then(Value::as_object)
                .and_then(|custom| custom.get(&locale))
                .and_then(Value::as_str)
                .filter(|label| !label.trim().is_empty())
                .map(str::to_owned);

            json!({
                "key": group.key,
                "label": custom.unwrap_or(group.default_label),
                "total": group.total,
                "more_url": (opened.is_none() && group.total > group.results.len() as u64)
                    .then(|| format!("?search={query}&in={0}#search-{block_id}-{0}", urlencode(&group.key))),
                "results": group.results,
            })
        })
        .collect();

    Ok(json!({
        "term": term,
        "groups": groups,
        "pages": pages,
        "back_url": (opened.is_some() && sources.len() > 1).then(|| format!("?search={query}")),
    }))
}

async fn breadcrumb(content: &Value, owner: BlockOwner<'_>) -> laravel::Result<Value> {
    let crumbable = match owner {
        BlockOwner::Page(page) => Crumbable::Page(page),
        BlockOwner::Record(record) => Crumbable::Record(record),
        BlockOwner::Sample => return Ok(json!({ "trail": [] })),
    };
    let trail = breadcrumbs::trail(
        crumbable,
        flag(content, "showHome", true),
        &plain_text(&localized(content, "homeLabel")),
    )
    .await?;

    Ok(json!({ "trail": trail }))
}

async fn record_nav(content: &Value, owner: BlockOwner<'_>) -> laravel::Result<Value> {
    let BlockOwner::Record(record) = owner else {
        return Ok(json!({ "previous": null, "next": null }));
    };
    let neighbours = record_neighbour_query::for_record(record, flag(content, "sameCategory", false)).await?;
    let mut links = Map::new();

    for (direction, neighbour) in [("previous", neighbours.previous), ("next", neighbours.next)] {
        let link = match neighbour {
            Some(neighbour) => {
                let record_type = RecordType::query().find_or_fail(neighbour.record_type_id).await?;
                json!({
                    "url": neighbour.url(&record_type).await?,
                    "heading": neighbour.display_heading().await?,
                })
            }
            None => Value::Null,
        };
        links.insert(direction.to_owned(), link);
    }

    Ok(Value::Object(links))
}
