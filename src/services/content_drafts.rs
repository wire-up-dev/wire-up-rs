use laravel::db;
use laravel::db::Condition;
use serde_json::{Map, Value, json};

use crate::localization;
use crate::models::behaviours::{
    Content, DRAFT_SOURCE, HasPublishing, PublishingStatus, UNPUBLISH_AT, normalize_snapshot, snapshot_hash,
    unpublish_text,
};
use crate::models::{Revision, User};
use crate::services::block_html_sanitizer;
use crate::services::content_actions::{self, Change, ManagedContent};
use crate::services::content_editor::CheckedContent;
use crate::services::editor_media::{self, MediaInput, MediaRole};
use crate::services::revision_history;

pub const DRAFT_SAVED: &str = "Draft saved.";
pub const DRAFT_DISCARDED: &str = "Draft discarded.";
pub const NO_CHANGES: &str = "There are no changes to save as a draft.";
pub const NOT_PUBLISHED: &str = "Only published content can have a draft.";
pub const UNPUBLISHED_CHANGES: &str = "Unpublished changes";

pub struct DraftInput {
    pub checked: CheckedContent,
    pub media: MediaInput,
    pub metadata: Value,
    pub data: Option<Map<String, Value>>,
}

pub fn allowed<C: HasPublishing>(content: &C) -> bool {
    content.computed_status() == PublishingStatus::Published
}

fn array(value: &Value) -> Vec<Value> {
    value.as_array().cloned().unwrap_or_default()
}

pub fn live_content<C: HasPublishing>(live: &Value, owner: &C) -> Value {
    let mut content = live.clone();
    content["published_locales"] = json!(owner.published_locales());
    if let Some(at) = owner.unpublish_at() {
        content[UNPUBLISH_AT] = json!(unpublish_text(at));
    }
    content["new_categories"] = json!([]);

    normalize_snapshot(content)
}

pub fn edited_content(live: &Value, input: DraftInput) -> Value {
    let DraftInput {
        checked,
        media,
        mut metadata,
        data,
    } = input;
    let published_locales = metadata
        .as_object_mut()
        .and_then(|metadata| metadata.remove("published_locales"))
        .unwrap_or_else(|| json!([]));
    let unpublish_at = metadata
        .as_object_mut()
        .and_then(|metadata| metadata.remove(UNPUBLISH_AT));
    let mut snapshot = live.clone();

    for (key, texts) in [
        ("title", checked.texts.get("title")),
        ("description", checked.texts.get("description")),
        ("slugs", Some(&checked.slugs)),
    ] {
        let mut merged = snapshot[key].as_object().cloned().unwrap_or_default();
        for (locale, text) in texts.into_iter().flatten() {
            merged.insert(locale.clone(), json!(text));
        }
        snapshot[key] = Value::Object(merged);
    }

    if let Some(blocks) = checked.blocks {
        snapshot["blocks"] = blocks
            .into_iter()
            .map(|block| {
                let content = block_html_sanitizer::for_block(&block.r#type, block.content);
                json!({ "id": block.id, "type": block.r#type, "content": content })
            })
            .collect();
    }

    snapshot["media"] = Value::Array(editor_media::merged_rows(&array(&live["media"]), &media));
    snapshot["categories"] = json!(checked.categories);
    snapshot["metadata"] = metadata;
    snapshot["published_locales"] = published_locales;
    if let Some(at) = unpublish_at {
        snapshot[UNPUBLISH_AT] = at;
    }
    snapshot["new_categories"] = json!(checked.new_categories);
    if let Some(data) = data {
        snapshot["data"] = Value::Object(data);
    }

    normalize_snapshot(snapshot)
}

pub async fn save<C: ManagedContent>(content: &C, input: DraftInput) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let live = content.revision_snapshot().await?;
        let mut draft = edited_content(&live, input);

        if draft == live_content(&live, content) {
            content.discard_draft().await?;

            return Ok(false);
        }

        let base = match content.draft_row().await? {
            Some(existing) => existing.content["base"].clone(),
            None => json!(snapshot_hash(&live)?),
        };
        draft["base"] = base;

        if content.store_draft(normalize_snapshot(draft)).await? {
            content_actions::log(content, Change::DraftSaved).await?;
        }

        Ok(true)
    })
    .await
}

pub async fn discard<C: ManagedContent>(content: &C) -> laravel::Result<()> {
    db::transaction(async |_| {
        if content.discard_draft().await? {
            content_actions::log(content, Change::DraftDiscarded).await?;
        }

        Ok(())
    })
    .await
}

pub async fn load_form(
    content: &Value,
    form: &mut Value,
    roles: &[MediaRole],
    menu_keys: &[String],
) -> laravel::Result<()> {
    revision_history::restore_form(content, form, roles, menu_keys).await?;

    let active = localization::active_locale_codes().await?;
    form["published_locales"] = array(&content["published_locales"])
        .into_iter()
        .filter(|locale| active.iter().any(|code| locale == code))
        .collect();
    form[UNPUBLISH_AT] = content.get(UNPUBLISH_AT).cloned().unwrap_or(Value::Null);
    let mut categories = array(&form["categories"]);
    categories.extend(array(&content["new_categories"]));
    form["categories"] = Value::Array(categories);

    Ok(())
}

pub async fn notice<C: ManagedContent>(content: &C, draft: &Revision, viewer: &User) -> laravel::Result<Value> {
    let live = snapshot_hash(&content.revision_snapshot().await?)?;

    Ok(json!({
        "saved_at": draft.created_at.map(|saved_at| saved_at.to_string()),
        "author": revision_history::author_name(draft.user_id, viewer).await?,
        "live_changed": draft.content["base"].as_str() != Some(live.as_str()),
    }))
}

pub fn with_draft<C: Content>() -> Condition {
    C::key_column().is_in(
        Revision::query()
            .filter(Revision::revisionable_type.eq(C::revisionable()) & Revision::source.eq(DRAFT_SOURCE))
            .select_column(Revision::revisionable_id),
    )
}

pub async fn drafted_ids<C: Content>(ids: &[i64]) -> laravel::Result<Vec<i64>> {
    Revision::query()
        .filter(
            Revision::revisionable_type.eq(C::revisionable())
                & Revision::source.eq(DRAFT_SOURCE)
                & Revision::revisionable_id.is_in(ids.to_vec()),
        )
        .pluck(Revision::revisionable_id)
        .await
}

pub async fn all() -> laravel::Result<Vec<Revision>> {
    Revision::query()
        .filter(Revision::source.eq(DRAFT_SOURCE))
        .order_by(Revision::id)
        .get()
        .await
}
