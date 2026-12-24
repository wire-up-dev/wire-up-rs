use std::collections::BTreeMap;

use laravel::str::Str;
use serde_json::{Value, json};

use crate::blocks::BlockType;
use crate::localization;
use crate::models::behaviours::{Content, HasPublishing, HasSeo, HasTranslations, block_plain_text, html_to_text};
use crate::models::{Block, Page, Record, RecordType};
use crate::services::admin_shell::Access;
use crate::services::block_editor::with_defaults;
use crate::services::linked_blocks;
use crate::services::search_words::every_word;
use crate::services::site_search_query::matching_search;

const PER_GROUP: u64 = 6;

pub enum Source {
    Page(Page),
    Record(Record),
}

async fn block_counts<C: Content>(ids: &[i64]) -> laravel::Result<BTreeMap<i64, usize>> {
    let mut counts = BTreeMap::new();

    for block in Block::query()
        .filter(Block::blockable_type.eq(C::blockable()) & Block::blockable_id.is_in(ids.to_vec()))
        .get()
        .await?
    {
        *counts.entry(block.blockable_id).or_insert(0) += 1;
    }

    Ok(counts)
}

async fn title_or_untitled(title: String) -> String {
    if title.is_empty() {
        localization::t("Untitled").await
    } else {
        title
    }
}

async fn items<C: HasTranslations>(kind: &str, owners: Vec<C>) -> laravel::Result<Vec<Value>> {
    let ids: Vec<i64> = owners.iter().map(Content::key).collect();
    let counts = block_counts::<C>(&ids).await?;
    let mut items = Vec::new();

    for owner in owners {
        items.push(json!({
            "type": kind,
            "id": owner.key(),
            "title": title_or_untitled(owner.translation("title").await?).await,
            "blocks": counts.get(&owner.key()).copied().unwrap_or_default(),
        }));
    }

    Ok(items)
}

fn has_blocks<C: Content>() -> laravel::db::Condition {
    C::key_column().is_in(
        Block::query()
            .filter(Block::blockable_type.eq(C::blockable()))
            .select_column(Block::blockable_id),
    )
}

pub async fn search(access: &Access, term: &str, exclude: Option<(&str, i64)>) -> laravel::Result<Vec<Value>> {
    let term = term.trim();
    let mut groups = Vec::new();

    if access.can("pages.view") {
        let mut condition = has_blocks::<Page>();
        if !term.is_empty() {
            condition &= every_word(term, |word| Page::translation_like("title", word));
        }
        if let Some(("page", id)) = exclude {
            condition &= Page::id.ne(id);
        }
        let pages = Page::query()
            .filter(condition)
            .latest(Page::updated_at)
            .limit(PER_GROUP)
            .get()
            .await?;
        groups.push(json!({ "heading": localization::t("Pages").await, "items": items("page", pages).await? }));
    }

    for record_type in RecordType::query().order_by(RecordType::position).get().await? {
        if record_type.admin_only || !access.can(&format!("records.{}.view", record_type.key)) {
            continue;
        }

        let mut condition = has_blocks::<Record>() & Record::record_type_id.eq(record_type.id);
        if !term.is_empty() {
            condition &= matching_search(term, &record_type);
        }
        if let Some(("record", id)) = exclude {
            condition &= Record::id.ne(id);
        }
        let records = Record::query()
            .filter(condition)
            .latest(Record::updated_at)
            .limit(PER_GROUP)
            .get()
            .await?;
        groups.push(json!({
            "heading": record_type.display_name().await?,
            "items": items("record", records).await?,
        }));
    }

    Ok(groups
        .into_iter()
        .filter(|group| group["items"].as_array().is_some_and(|items| !items.is_empty()))
        .collect())
}

pub async fn viewable(access: &Access, kind: &str, id: i64) -> laravel::Result<Option<Source>> {
    match kind {
        "page" if access.can("pages.view") => Ok(Page::find(id).await?.map(Source::Page)),
        "record" => {
            let Some(record) = Record::find(id).await? else {
                return Ok(None);
            };
            let record_type = RecordType::query().find_or_fail(record.record_type_id).await?;

            Ok(
                (!record_type.admin_only && access.can(&format!("records.{}.view", record_type.key)))
                    .then_some(Source::Record(record)),
            )
        }
        _ => Ok(None),
    }
}

pub fn summary(block: &Block, locale: &str) -> String {
    let content = block.content.clone().unwrap_or(Value::Null);
    let heading = content
        .get("heading")
        .and_then(|heading| heading.get(locale))
        .and_then(Value::as_str)
        .map(html_to_text)
        .unwrap_or_default();

    if heading.is_empty() {
        block_plain_text(&content, locale).limit(90)
    } else {
        heading
    }
}

pub async fn title_of<C: HasTranslations>(owner: &C) -> laravel::Result<String> {
    Ok(title_or_untitled(owner.translation("title").await?).await)
}

async fn listing<C: HasSeo + HasPublishing + HasTranslations>(access: &Access, owner: &C) -> laravel::Result<Value> {
    let locale = localization::current_locale();
    let mut blocks = Vec::new();
    for block in owner.block_rows().await? {
        let Some(block) = linked_blocks::original_for(access, block).await? else {
            continue;
        };
        if let Some(block_type) = BlockType::from_value(&block.r#type) {
            blocks.push(json!({
                "id": block.id,
                "label": block_type.label(),
                "icon": block_type.icon(),
                "summary": summary(&block, &locale),
            }));
        }
    }

    Ok(json!({
        "title": title_of(owner).await?,
        "public": owner.is_live_in_locale(None).await? && !owner.is_members_only(),
        "blocks": blocks,
    }))
}

pub async fn blocks_of(access: &Access, source: &Source) -> laravel::Result<Value> {
    match source {
        Source::Page(page) => listing(access, page).await,
        Source::Record(record) => listing(access, record).await,
    }
}

pub async fn copyable(access: &Access, block_id: i64) -> laravel::Result<Option<Value>> {
    let Some(block) = Block::find(block_id).await? else {
        return Ok(None);
    };
    let kind = if block.blockable_type == <Page as Content>::blockable() {
        "page"
    } else {
        "record"
    };

    if viewable(access, kind, block.blockable_id).await?.is_none()
        || matches!(BlockType::from_value(&block.r#type), None | Some(BlockType::Linked))
    {
        return Ok(None);
    }

    Ok(Some(json!({
        "type": block.r#type,
        "content": with_defaults(&block.r#type, block.content.as_ref().unwrap_or(&Value::Null)),
        "original": linked_blocks::original_json(access, &block).await?,
    })))
}
