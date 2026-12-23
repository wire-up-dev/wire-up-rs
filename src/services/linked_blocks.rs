use std::collections::{BTreeMap, BTreeSet};

use laravel::model::{MorphType, update};
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::blocks::{BlockRow, BlockType};
use crate::localization;
use crate::models::behaviours::{Content, DELETED_SOURCE, DRAFT_SOURCE, snapshot_hash};
use crate::models::{Block, Page, Record, RecordType, Revision};
use crate::services::admin_shell::Access;
use crate::services::block_sources::{self, Source};

pub const NOT_LINKABLE: &str =
    "This block can’t be shown here. Its original was deleted, or you don’t have access to it.";

fn target(block_type: &str, content: Option<&Value>) -> Option<i64> {
    if block_type != BlockType::Linked.value() {
        return None;
    }

    match content?.get("block")? {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

fn is_page(block: &Block) -> bool {
    block.blockable_type == MorphType::of::<Page>()
}

async fn originals(ids: impl IntoIterator<Item = i64>) -> laravel::Result<BTreeMap<i64, Block>> {
    let ids: BTreeSet<i64> = ids.into_iter().collect();
    if ids.is_empty() {
        return Ok(BTreeMap::new());
    }

    let blocks: Vec<Block> = Block::query()
        .filter(Block::id.is_in(ids) & Block::r#type.ne(BlockType::Linked.value()))
        .get()
        .await?;
    let records: Vec<i64> = blocks
        .iter()
        .filter(|block| !is_page(block))
        .map(|block| block.blockable_id)
        .collect();
    let private: Vec<i64> = if records.is_empty() {
        Vec::new()
    } else {
        let types = RecordType::query()
            .filter(RecordType::admin_only.eq(true))
            .select_column(RecordType::id);
        Record::query()
            .filter(Record::id.is_in(records) & Record::record_type_id.is_in(types))
            .pluck(Record::id)
            .await?
    };

    Ok(blocks
        .into_iter()
        .filter(|block| is_page(block) || !private.contains(&block.blockable_id))
        .map(|block| (block.id, block))
        .collect())
}

fn shown_content(original: Option<&Value>, link: Option<&Value>) -> Value {
    let mut content = original.and_then(Value::as_object).cloned().unwrap_or_default();
    let anchor = link
        .and_then(|link| link.get("anchor"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    content.insert("anchor".to_owned(), json!(anchor));

    Value::Object(content)
}

pub async fn resolved(rows: Vec<BlockRow>) -> laravel::Result<Vec<BlockRow>> {
    let originals = originals(rows.iter().filter_map(|row| target(&row.r#type, row.content.as_ref()))).await?;
    let linked = BlockType::Linked.value();

    Ok(rows
        .into_iter()
        .filter_map(|row| {
            if row.r#type != linked {
                return Some(row);
            }
            let original = originals.get(&target(&row.r#type, row.content.as_ref())?)?;

            Some(BlockRow {
                id: row.id,
                r#type: original.r#type.clone(),
                content: Some(shown_content(original.content.as_ref(), row.content.as_ref())),
                created_at: original.created_at,
            })
        })
        .collect())
}

pub async fn find(id: i64) -> laravel::Result<Option<Block>> {
    let Some(mut block) = Block::find(id).await? else {
        return Ok(None);
    };
    let Some(target) = target(&block.r#type, block.content.as_ref()) else {
        return Ok(Some(block));
    };

    Ok(originals([target]).await?.remove(&target).map(|original| {
        block.content = Some(shown_content(original.content.as_ref(), block.content.as_ref()));
        block.r#type = original.r#type;
        block
    }))
}

async fn links_to(ids: &[i64]) -> laravel::Result<Vec<(i64, Block)>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    Ok(Block::query()
        .filter(Block::r#type.eq(BlockType::Linked.value()))
        .order_by(Block::id)
        .get()
        .await?
        .into_iter()
        .filter_map(|block| {
            let target = target(&block.r#type, block.content.as_ref())?;
            ids.contains(&target).then_some((target, block))
        })
        .collect())
}

pub async fn keep_copies(ids: &[i64]) -> laravel::Result<()> {
    let originals = originals(ids.iter().copied()).await?;
    if originals.is_empty() {
        return Ok(());
    }
    let kept: Vec<i64> = originals.keys().copied().collect();

    for (target, mut link) in links_to(&kept).await? {
        let original = &originals[&target];
        let content = shown_content(original.content.as_ref(), link.content.as_ref());
        update!(link {
            r#type: original.r#type.clone(),
            content: Some(content),
        })
        .await?;
    }

    keep_draft_copies(&originals).await
}

async fn keep_draft_copies(originals: &BTreeMap<i64, Block>) -> laravel::Result<()> {
    for mut draft in Revision::query()
        .filter(Revision::source.is_in([DRAFT_SOURCE, DELETED_SOURCE]))
        .get()
        .await?
    {
        let mut content = draft.content.clone();
        let mut changed = false;

        for block in content
            .get_mut("blocks")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            let block_type = block.get("type").and_then(Value::as_str).unwrap_or_default();
            let Some(original) = target(block_type, block.get("content")).and_then(|target| originals.get(&target))
            else {
                continue;
            };
            let copy = shown_content(original.content.as_ref(), block.get("content"));
            block["type"] = json!(original.r#type);
            block["content"] = copy;
            changed = true;
        }

        if changed {
            let hash = snapshot_hash(&content)?;
            update!(draft { content, hash }).await?;
        }
    }

    Ok(())
}

fn owner(block: &Block) -> (bool, i64) {
    (is_page(block), block.blockable_id)
}

pub async fn places_keeping_copies<C: Content>(ids: &[i64]) -> laravel::Result<usize> {
    let blocks: Vec<i64> = Block::query()
        .filter(Block::blockable_type.eq(C::blockable()) & Block::blockable_id.is_in(ids.to_vec()))
        .pluck(Block::id)
        .await?;
    let deleted = |block: &Block| block.blockable_type == C::blockable() && ids.contains(&block.blockable_id);

    Ok(links_to(&blocks)
        .await?
        .iter()
        .filter(|(_, link)| !deleted(link))
        .map(|(_, link)| owner(link))
        .collect::<BTreeSet<_>>()
        .len())
}

async fn source_of(access: &Access, block: &Block) -> laravel::Result<Option<Source>> {
    let kind = if is_page(block) { "page" } else { "record" };

    block_sources::viewable(access, kind, block.blockable_id).await
}

pub async fn original_for(access: &Access, block: Block) -> laravel::Result<Option<Block>> {
    if block.r#type != BlockType::Linked.value() {
        return Ok(Some(block));
    }
    let Some(target) = target(&block.r#type, block.content.as_ref()) else {
        return Ok(None);
    };
    let Some(original) = originals([target]).await?.remove(&target) else {
        return Ok(None);
    };

    Ok(source_of(access, &original).await?.map(|_| original))
}

async fn already_linked(block_id: Option<i64>, target_id: i64) -> laravel::Result<bool> {
    let Some(block_id) = block_id else {
        return Ok(false);
    };

    Ok(Block::find(block_id)
        .await?
        .is_some_and(|block| target(&block.r#type, block.content.as_ref()) == Some(target_id)))
}

pub async fn check(errors: &mut InvalidInput, access: &Access, blocks: &[Value]) -> laravel::Result<()> {
    for (index, block) in blocks.iter().enumerate() {
        if is_link(block) && !allowed(access, block).await? {
            errors.add(format!("blocks.{index}.type"), localization::t(NOT_LINKABLE).await);
        }
    }

    Ok(())
}

fn is_link(block: &Value) -> bool {
    block.get("type").and_then(Value::as_str) == Some(BlockType::Linked.value())
}

async fn allowed(access: &Access, block: &Value) -> laravel::Result<bool> {
    let Some(target_id) = target(BlockType::Linked.value(), block.get("content")) else {
        return Ok(false);
    };
    let Some(original) = originals([target_id]).await?.remove(&target_id) else {
        return Ok(false);
    };
    let block_id = block.get("id").and_then(Value::as_i64);

    Ok(already_linked(block_id, target_id).await? || source_of(access, &original).await?.is_some())
}

pub async fn visible(access: &Access, blocks: &[Value]) -> laravel::Result<Vec<Value>> {
    let mut visible = Vec::new();

    for block in blocks {
        if !is_link(block) || allowed(access, block).await? {
            visible.push(block.clone());
        }
    }

    Ok(visible)
}

async fn owner_title(block: &Block) -> laravel::Result<Option<String>> {
    Ok(if is_page(block) {
        match Page::find(block.blockable_id).await? {
            Some(page) => Some(block_sources::title_of(&page).await?),
            None => None,
        }
    } else {
        match Record::find(block.blockable_id).await? {
            Some(record) => Some(block_sources::title_of(&record).await?),
            None => None,
        }
    })
}

async fn edit_url(access: &Access, source: Option<&Source>) -> laravel::Result<Option<String>> {
    Ok(match source {
        Some(Source::Page(page)) if access.can("pages.edit") => Some(format!("/admin/pages/{}/edit", page.id)),
        Some(Source::Record(record)) => {
            let record_type = RecordType::query().find_or_fail(record.record_type_id).await?;
            access
                .can(&format!("records.{}.edit", record_type.key))
                .then(|| format!("/admin/records/{}/{}/edit", record_type.key, record.id))
        }
        _ => None,
    })
}

pub async fn for_editor(access: &Access, blocks: &[Value]) -> laravel::Result<Value> {
    let targets = blocks.iter().filter_map(|block| {
        target(
            block.get("type").and_then(Value::as_str).unwrap_or_default(),
            block.get("content"),
        )
    });
    let mut shown = Map::new();
    for (id, block) in originals(targets).await? {
        shown.insert(id.to_string(), original_json(access, &block).await?);
    }

    let ids: Vec<i64> = blocks
        .iter()
        .filter_map(|block| block.get("id").and_then(Value::as_i64))
        .collect();
    let mut places: BTreeMap<i64, BTreeMap<(bool, i64), String>> = BTreeMap::new();
    for (target, link) in links_to(&ids).await? {
        if let Some(title) = owner_title(&link).await? {
            places.entry(target).or_default().insert(owner(&link), title);
        }
    }
    let places: Map<String, Value> = places
        .into_iter()
        .map(|(id, titles)| (id.to_string(), titles.into_values().collect()))
        .collect();

    Ok(json!({ "originals": shown, "places": places }))
}

pub async fn original_json(access: &Access, block: &Block) -> laravel::Result<Value> {
    let source = source_of(access, block).await?;

    Ok(json!({
        "label": BlockType::from_value(&block.r#type).map(BlockType::label).unwrap_or_default(),
        "summary": block_sources::summary(block, &localization::current_locale()),
        "page": owner_title(block).await?.unwrap_or_default(),
        "edit_url": edit_url(access, source.as_ref()).await?,
        "can_copy": source.is_some(),
    }))
}
