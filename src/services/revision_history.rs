use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::blocks::BlockType;
use crate::localization;
use crate::models::behaviours::{HasBlocks, HasRevisions, RevisionSource};
use crate::models::{Category, Media, Revision, User};
use crate::services::block_editor::with_defaults;
use crate::services::editor_media::{MediaRole, item_json};
use crate::services::{block_media, content_editor};

pub async fn history<C: HasRevisions>(content: &C, viewer: &User) -> laravel::Result<Vec<Value>> {
    let mut names: HashMap<i64, String> = HashMap::new();
    let mut entries = Vec::new();

    for (index, revision) in content.revision_rows().await?.into_iter().enumerate() {
        let source = RevisionSource::parse(&revision.source).unwrap_or_default();
        let author = match (source, revision.user_id) {
            (RevisionSource::Editor, Some(user_id)) => {
                if let Some(name) = names.get(&user_id) {
                    name.clone()
                } else {
                    let name = author_name(Some(user_id), viewer).await?;
                    names.insert(user_id, name.clone());
                    name
                }
            }
            (RevisionSource::Editor, None) => localization::t("Someone").await,
            (RevisionSource::Assistant, _) => localization::t("AI assistant").await,
            (RevisionSource::Agent, _) => localization::t("AI agent").await,
            (RevisionSource::System, _) => localization::t("System").await,
        };

        entries.push(json!({
            "id": revision.id,
            "created_at": revision.created_at.map(|created_at| created_at.to_string()),
            "author": author,
            "current": index == 0,
        }));
    }

    Ok(entries)
}

pub async fn author_name(user_id: Option<i64>, viewer: &User) -> laravel::Result<String> {
    let author = match user_id {
        Some(user_id) => User::find(user_id).await?,
        None => None,
    };

    match author {
        Some(user) => user.visible_name(Some(viewer)).await,
        None => Ok(localization::t("Someone").await),
    }
}

pub async fn requested<C: HasRevisions>(content: &C, id: Option<i64>) -> laravel::Result<Option<Revision>> {
    let Some(id) = id else {
        return Ok(None);
    };

    Revision::query()
        .filter(content.revision_owner() & Revision::id.eq(id))
        .first()
        .await
}

pub async fn restore_form(
    revision: &Revision,
    form: &mut Value,
    roles: &[MediaRole],
    menu_keys: &[String],
) -> laravel::Result<()> {
    let content = &revision.content;
    let locales = localization::active_locale_codes().await?;

    for key in ["title", "description", "slugs"] {
        let texts = content.get(key).and_then(Value::as_object);
        form[key] = Value::Object(
            locales
                .iter()
                .map(|locale| {
                    let text = texts
                        .and_then(|texts| texts.get(locale))
                        .map(|text| match text {
                            Value::String(text) => text.clone(),
                            Value::Null => String::new(),
                            other => other.to_string(),
                        })
                        .unwrap_or_default();
                    (locale.clone(), json!(text))
                })
                .collect(),
        );
    }

    form["media"] = restored_media(content, roles).await?;
    form["categories"] = json!(restored_categories(content).await?);
    let metadata = content.get("metadata").cloned().unwrap_or_else(|| json!({}));
    content_editor::apply_metadata(form, Some(&metadata), menu_keys).await?;

    Ok(())
}

pub async fn restored_blocks<C: HasBlocks>(content: &C, revision: &Revision) -> laravel::Result<Vec<Value>> {
    let existing: Vec<i64> = content
        .block_entries()
        .await?
        .into_iter()
        .map(|block| block.id)
        .collect();
    let mut blocks: Vec<Value> = revision
        .content
        .get("blocks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|block| {
            let block_type = block.get("type").and_then(Value::as_str)?;
            let id = block
                .get("id")
                .and_then(Value::as_i64)
                .filter(|id| existing.contains(id))
                .map_or_else(|| json!(format!("new-{}", laravel::str::uuid())), |id| json!(id));
            let stored = block
                .get("content")
                .filter(|content| content.is_object())
                .cloned()
                .unwrap_or_else(|| json!({}));

            Some(json!({
                "id": id,
                "type": block_type,
                "content": with_defaults(block_type, &stored),
            }))
        })
        .collect();

    block_media::editor_block_media(blocks.iter_mut().filter_map(|block| {
        let block_type = block
            .get("type")
            .and_then(Value::as_str)
            .and_then(BlockType::from_value)?;
        Some((block_type, block.get_mut("content")?))
    }))
    .await?;

    Ok(blocks)
}

async fn restored_media(content: &Value, roles: &[MediaRole]) -> laravel::Result<Value> {
    let rows: Vec<&Value> = content
        .get("media")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .collect();
    let ids: Vec<i64> = rows
        .iter()
        .filter_map(|row| row.get("media_id").and_then(Value::as_i64))
        .collect();
    let found: HashMap<i64, Media> = Media::query()
        .filter(Media::id.is_in(ids))
        .get()
        .await?
        .into_iter()
        .map(|media| (media.id, media))
        .collect();
    let mut media = Map::new();

    for role in roles {
        let mut localized = Map::new();
        for locale in &role.locales {
            let mut matching: Vec<&&Value> = rows
                .iter()
                .filter(|row| {
                    row.get("role").and_then(Value::as_str) == Some(role.role.as_str())
                        && row.get("locale").and_then(Value::as_str) == Some(locale.as_str())
                })
                .collect();
            matching.sort_by_key(|row| row.get("position").and_then(Value::as_i64).unwrap_or_default());
            let items: Vec<Value> = matching
                .into_iter()
                .filter_map(|row| {
                    let media = found.get(&row.get("media_id").and_then(Value::as_i64)?)?;
                    Some(item_json(
                        media,
                        row.get("crop").filter(|crop| !crop.is_null()),
                        row.get("metadata").filter(|metadata| !metadata.is_null()),
                    ))
                })
                .collect();
            localized.insert(locale.clone(), Value::Array(items));
        }
        media.insert(role.role.clone(), Value::Object(localized));
    }

    Ok(Value::Object(media))
}

async fn restored_categories(content: &Value) -> laravel::Result<Vec<i64>> {
    let ids: Vec<i64> = content
        .get("categories")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_i64)
        .collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    Ok(Category::query()
        .filter(Category::id.is_in(ids))
        .order_by(Category::id)
        .get()
        .await?
        .into_iter()
        .map(|category| category.id)
        .collect())
}
