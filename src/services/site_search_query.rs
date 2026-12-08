use std::collections::BTreeMap;

use laravel::db::Condition;
use laravel::str::Str;
use serde::Serialize;
use serde_json::Value;

use crate::localization;
use crate::models::behaviours::strip_tags;
use crate::models::{HasPublishing, HasSeo, HasSlugs, HasTranslations, Page, Record, RecordType};
use crate::services::media_urls::media_image_url;

#[derive(Clone, Debug, Serialize)]
pub struct SearchResult {
    pub title: String,
    pub excerpt: String,
    pub url: String,
    pub image: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SearchGroup {
    pub key: String,
    pub default_label: String,
    pub total: u64,
    pub results: Vec<SearchResult>,
}

pub async fn search(
    query: &str,
    sources: &[String],
    per_type: i64,
    is_guest: bool,
) -> laravel::Result<Vec<SearchGroup>> {
    let query = query.trim();
    if query.is_empty() || sources.is_empty() {
        return Ok(Vec::new());
    }

    let per_type = per_type.clamp(1, 24).unsigned_abs();
    let type_ids: Vec<i64> = sources
        .iter()
        .filter(|source| source.as_str() != "pages")
        .filter_map(|source| source.trim().parse::<f64>().ok().map(|id| id as i64))
        .collect();
    let types: BTreeMap<i64, RecordType> = if type_ids.is_empty() {
        BTreeMap::new()
    } else {
        RecordType::query()
            .filter(RecordType::id.is_in(type_ids))
            .get()
            .await?
            .into_iter()
            .map(|record_type| (record_type.id, record_type))
            .collect()
    };

    let mut groups = Vec::new();
    for source in sources {
        let group = if source == "pages" {
            pages_group(query, per_type, is_guest).await?
        } else {
            match source.trim().parse::<f64>().ok().and_then(|id| types.get(&(id as i64))) {
                Some(record_type) => record_group(record_type, query, per_type, is_guest).await?,
                None => None,
            }
        };

        groups.extend(group);
    }

    Ok(groups)
}

pub fn matching_search(search: &str, record_type: &RecordType) -> Condition {
    let locale = localization::current_locale();
    let pattern = format!("%{search}%");
    let mut condition = Record::translation_like("title", search)
        | Record::data.path(format!("heading->{locale}")).like(pattern.clone());

    for (key, translatable) in record_type.searchable_fields() {
        let path = if translatable { format!("{key}->{locale}") } else { key };
        condition |= Record::data.path(path).like(pattern.clone());
    }

    condition
}

async fn record_group(
    record_type: &RecordType,
    query: &str,
    per_type: u64,
    is_guest: bool,
) -> laravel::Result<Option<SearchGroup>> {
    if !record_type.has_detail_page {
        return Ok(None);
    }

    let base = Record::visible_to_visitor(
        Record::query().filter(
            Record::record_type_id.eq(record_type.id)
                & Record::published_in_locale(None).await?
                & matching_search(query, record_type),
        ),
        is_guest,
    );
    let total = base.count().await?;
    if total == 0 {
        return Ok(None);
    }

    let mut results = Vec::new();
    for record in base.order_by(Record::published_at.desc()).limit(per_type).get().await? {
        results.push(SearchResult {
            title: record.display_heading().await?,
            excerpt: record.display_excerpt(160).await?,
            url: record.url(record_type).await?,
            image: record
                .primary_image(record_type)
                .await?
                .map(|item| media_image_url(&item, 800)),
        });
    }

    Ok(Some(SearchGroup {
        key: record_type.id.to_string(),
        default_label: record_type.display_name().await?,
        total,
        results,
    }))
}

async fn pages_group(query: &str, per_type: u64, is_guest: bool) -> laravel::Result<Option<SearchGroup>> {
    let base = Page::visible_to_visitor(
        Page::query().filter(
            Page::published_in_locale(None).await?
                & (Page::translation_like("title", query) | Page::translation_like("description", query)),
        ),
        is_guest,
    );
    let total = base.count().await?;
    if total == 0 {
        return Ok(None);
    }

    let mut results = Vec::new();
    for page in base.order_by(Page::published_at.desc()).limit(per_type).get().await? {
        let description = page.translation("description").await?;
        let source = if description.is_empty() {
            page.plain_text(None).await?
        } else {
            description
        };
        let slug = page.slug().await?;

        results.push(SearchResult {
            title: page.translation("title").await?,
            excerpt: strip_tags(&source).squish().limit(160),
            url: localization::url(&format!("/{slug}")).await,
            image: None,
        });
    }

    Ok(Some(SearchGroup {
        key: "pages".to_owned(),
        default_label: localization::t("Pages").await,
        total,
        results,
    }))
}

pub fn sources_from(content: &Value) -> Vec<String> {
    let items: Vec<&Value> = match content.get("sources") {
        Some(Value::Array(items)) => items.iter().collect(),
        Some(Value::Object(items)) => items.values().collect(),
        Some(Value::Null) | None => Vec::new(),
        Some(value) => vec![value],
    };

    items
        .into_iter()
        .filter_map(|item| match item {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            Value::Bool(true) => Some("1".to_owned()),
            Value::Bool(false) => Some(String::new()),
            _ => None,
        })
        .collect()
}
