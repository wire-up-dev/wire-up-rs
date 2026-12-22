use laravel::cache;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::url::temporary_signed_route;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::blocks::{BlockRow, BlockType};
use crate::http::handlers::site;
use crate::localization;
use crate::models::behaviours::HasSlugs;
use crate::models::{Page, Record, RecordType, Revision};
use crate::services::block_media;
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

pub async fn draft_preview_url(kind: &str, id: i64, locale: &str) -> laravel::Result<String> {
    let url = temporary_signed_route(site::draft, PREVIEW_DAYS.days(), (kind.to_owned(), id))?;

    Ok(localization::localized_url(&url, locale).await)
}

pub const DRAFT_MINUTES: i64 = 30;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PageDraft {
    pub page_id: i64,
    pub locale: String,
    pub title: String,
    pub description: String,
    pub layout: Value,
    pub blocks: Vec<BlockRow>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RecordDraft {
    pub record_id: i64,
    pub locale: String,
    pub title: String,
    pub description: String,
    pub layout: Value,
    pub data: Value,
    #[serde(default)]
    pub media: Option<Vec<Value>>,
    pub blocks: Vec<BlockRow>,
}

fn draft_key(kind: &str, id: i64, user_id: i64, token: &str) -> String {
    format!("{kind}-preview:{id}:{user_id}:{token}")
}

async fn store_draft<T: Serialize + Sync>(kind: &str, id: i64, draft: &T, user_id: i64) -> laravel::Result<String> {
    let token = laravel::str::uuid().to_string();
    cache::put(&draft_key(kind, id, user_id, &token), draft, DRAFT_MINUTES.minutes()).await?;

    Ok(token)
}

fn block_rows(blocks: &[Value]) -> Vec<BlockRow> {
    let now: Timestamp = laravel::now().into();

    blocks
        .iter()
        .filter_map(|block| {
            let r#type = block.get("type").and_then(Value::as_str)?.to_owned();
            let content = block
                .get("content")
                .filter(|content| content.is_object())
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new()));

            Some(BlockRow {
                id: block.get("id").and_then(Value::as_i64).unwrap_or_default(),
                r#type,
                content: Some(content),
                created_at: now,
            })
        })
        .collect()
}

pub async fn draft_blocks(blocks: &[Value]) -> laravel::Result<Vec<BlockRow>> {
    let mut rows = block_rows(blocks);

    block_media::store_block_media(rows.iter_mut().filter_map(|row| {
        let block_type = BlockType::from_value(&row.r#type)?;
        Some((block_type, row.content.as_mut()?))
    }))
    .await?;

    Ok(rows)
}

fn saved_text(draft: &Revision, key: &str, locale: &str) -> String {
    let texts = draft.content[key].as_object();
    let filled = |text: &&Value| text.as_str().is_some_and(|text| !text.is_empty());

    texts
        .and_then(|texts| texts.get(locale).filter(filled).or_else(|| texts.values().find(filled)))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn saved_blocks(draft: &Revision) -> Vec<BlockRow> {
    let blocks = draft.content["blocks"].as_array().map(Vec::as_slice);

    block_rows(blocks.unwrap_or_default())
}

pub fn saved_page_draft(page: &Page, draft: &Revision) -> PageDraft {
    let locale = localization::current_locale();

    PageDraft {
        page_id: page.id,
        title: saved_text(draft, "title", &locale),
        description: saved_text(draft, "description", &locale),
        layout: draft.content["metadata"]["layout"].clone(),
        blocks: saved_blocks(draft),
        locale,
    }
}

pub fn saved_record_draft(record: &Record, draft: &Revision) -> RecordDraft {
    let locale = localization::current_locale();

    RecordDraft {
        record_id: record.id,
        title: saved_text(draft, "title", &locale),
        description: saved_text(draft, "description", &locale),
        layout: draft.content["metadata"]["layout"].clone(),
        data: draft.content["data"].clone(),
        media: draft.content["media"].as_array().cloned(),
        blocks: saved_blocks(draft),
        locale,
    }
}

pub async fn store_page_draft(draft: &PageDraft, user_id: i64) -> laravel::Result<String> {
    store_draft("page", draft.page_id, draft, user_id).await
}

pub async fn page_draft(page_id: i64, user_id: i64, token: &str) -> laravel::Result<Option<PageDraft>> {
    Ok(cache::get::<PageDraft>(&draft_key("page", page_id, user_id, token))
        .await?
        .filter(|draft| draft.page_id == page_id))
}

pub async fn store_record_draft(draft: &RecordDraft, user_id: i64) -> laravel::Result<String> {
    store_draft("record", draft.record_id, draft, user_id).await
}

pub async fn record_draft(record_id: i64, user_id: i64, token: &str) -> laravel::Result<Option<RecordDraft>> {
    Ok(
        cache::get::<RecordDraft>(&draft_key("record", record_id, user_id, token))
            .await?
            .filter(|draft| draft.record_id == record_id),
    )
}
