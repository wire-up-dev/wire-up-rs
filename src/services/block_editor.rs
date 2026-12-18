use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::blocks::BlockType;
use crate::http::handlers::content_list::category_options;
use crate::localization;
use crate::models::behaviours::{BlockInput, HasBlocks, HasTranslations};
use crate::models::{Page, Record, RecordType};
use crate::services::block_media;
use crate::services::menu_resolver::MENU_ICONS;
use crate::services::settings;
use crate::services::site_settings::SiteSettings;
use crate::services::text_slug;

pub fn replace_recursive(base: &Value, replacement: &Value) -> Value {
    match (base, replacement) {
        (Value::Object(base), Value::Object(replacement)) => {
            let mut merged = base.clone();
            for (key, value) in replacement {
                let next = merged
                    .get(key)
                    .map_or_else(|| value.clone(), |current| replace_recursive(current, value));
                merged.insert(key.clone(), next);
            }
            Value::Object(merged)
        }
        (Value::Array(base), Value::Array(replacement)) => {
            let mut merged = base.clone();
            for (index, value) in replacement.iter().enumerate() {
                match merged.get_mut(index) {
                    Some(current) => *current = replace_recursive(current, value),
                    None => merged.push(value.clone()),
                }
            }
            Value::Array(merged)
        }
        (Value::Array(base), Value::Object(_)) if base.is_empty() => replacement.clone(),
        _ => replacement.clone(),
    }
}

pub fn with_defaults(block_type: &str, content: &Value) -> Value {
    let content = if content.is_object() {
        content.clone()
    } else {
        json!({})
    };
    let mut merged = match BlockType::from_value(block_type) {
        Some(block_type) => replace_recursive(&block_type.default_content(), &content),
        None => content,
    };

    if let Some(items) = merged.get_mut("items").and_then(Value::as_array_mut) {
        for item in items.iter_mut().filter(|item| item.is_object()) {
            let missing = item
                .get("id")
                .is_none_or(|id| id.is_null() || id.as_str().is_some_and(str::is_empty));
            if missing {
                item["id"] = json!(laravel::str::uuid().to_string());
            }
        }
    }

    merged
}

pub async fn editor_blocks<C: HasBlocks>(content: &C) -> laravel::Result<Vec<Value>> {
    let mut blocks: Vec<Value> = content
        .block_entries()
        .await?
        .into_iter()
        .map(|block| {
            json!({
                "id": block.id,
                "type": block.r#type,
                "content": with_defaults(&block.r#type, &block.content),
            })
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

pub fn block_types() -> Vec<Value> {
    BlockType::sorted()
        .into_iter()
        .map(|block_type| {
            json!({
                "value": block_type.value(),
                "label": block_type.label(),
                "icon": block_type.icon(),
                "description": block_type.description(),
                "has_anchor": block_type.has_anchor(),
                "max_items": block_type.max_items(),
                "default_content": block_type.default_content(),
                "default_item": block_type.default_item(),
            })
        })
        .collect()
}

pub async fn check_blocks(errors: &mut InvalidInput, blocks: &[Value]) -> laravel::Result<Vec<BlockInput>> {
    let mut inputs = Vec::new();
    let mut anchors: Vec<String> = Vec::new();

    for (index, block) in blocks.iter().enumerate() {
        let Some(block_type) = block
            .get("type")
            .and_then(Value::as_str)
            .and_then(BlockType::from_value)
        else {
            errors.add(
                format!("blocks.{index}.type"),
                localization::t("Choose a block type from the list.").await,
            );
            continue;
        };
        let mut content: Map<String, Value> = block
            .get("content")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();

        if block_type.has_anchor() {
            let mut anchor = text_slug::slug(content.get("anchor").and_then(Value::as_str).unwrap_or_default());
            if !anchor.is_empty() && anchors.contains(&anchor) {
                let mut suffix = 2;
                while anchors.contains(&format!("{anchor}-{suffix}")) {
                    suffix += 1;
                }
                anchor = format!("{anchor}-{suffix}");
            }
            if !anchor.is_empty() {
                anchors.push(anchor.clone());
            }
            content.insert("anchor".into(), json!(anchor));
        }

        inputs.push(BlockInput {
            id: block.get("id").and_then(Value::as_i64),
            r#type: block_type.value().to_owned(),
            content,
        });
    }

    let mut contents: Vec<(BlockType, Value)> = inputs
        .iter_mut()
        .filter_map(|input| {
            let block_type = BlockType::from_value(&input.r#type)?;
            Some((block_type, Value::Object(std::mem::take(&mut input.content))))
        })
        .collect();
    block_media::store_block_media(contents.iter_mut().map(|(block_type, content)| (*block_type, content))).await?;
    for (input, (_, mut content)) in inputs.iter_mut().zip(contents) {
        input.content = content.as_object_mut().map(std::mem::take).unwrap_or_default();
    }

    Ok(inputs)
}

const NEWSLETTER_PROVIDERS: [&str; 3] = ["mailchimp", "kit", "buttondown"];

pub async fn block_options() -> laravel::Result<Value> {
    let mut record_types = Vec::new();
    let mut bookable = Vec::new();

    for record_type in RecordType::query().order_by(RecordType::position).get().await? {
        if record_type.bookable {
            bookable.push(record_type.id);
        }
        let fields: Vec<Value> = record_type
            .displayable_fields()
            .iter()
            .map(|field| {
                json!({
                    "key": field.get("key").and_then(Value::as_str).unwrap_or_default(),
                    "label": record_type.field_label(field),
                })
            })
            .collect();
        record_types.push(json!({
            "id": record_type.id,
            "name": record_type.display_name().await?,
            "admin_only": record_type.admin_only,
            "fields": fields,
        }));
    }

    let mut services = Vec::new();
    for record in Record::query()
        .filter(Record::record_type_id.is_in(bookable))
        .order_by(Record::id)
        .get()
        .await?
    {
        let title = record.translation("title").await?;
        services.push(json!({
            "id": record.id,
            "title": if title.is_empty() { localization::t("Untitled").await } else { title },
        }));
    }

    let mut pages = Vec::new();
    for page in Page::all().await? {
        pages.push((page.translation("title").await?, page.id.to_string()));
    }
    pages.sort();
    let mut pages: Vec<Value> = pages
        .into_iter()
        .map(|(title, id)| json!({ "value": id, "label": title }))
        .collect();
    pages.push(json!({ "value": "auth:login", "label": localization::t("Login").await }));
    let site = SiteSettings::current().await?;
    if site.allows_registration() {
        pages.push(json!({ "value": "auth:register", "label": localization::t("Register").await }));
    }

    let stored = settings::cached().await?;
    let text = |key: &str| {
        settings::path(&stored, key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let newsletter =
        NEWSLETTER_PROVIDERS.contains(&text("newsletter_provider").as_str()) && !text("newsletter_api_key").is_empty();

    Ok(json!({
        "record_types": record_types,
        "pages": pages,
        "categories": category_options().await?,
        "services": services,
        "newsletter_connected": newsletter,
        "bookings_ready": !text("booking_timezone").is_empty(),
        "icons": MENU_ICONS.to_vec(),
        "header_bg": site.color("header_bg").unwrap_or_else(|| "#ffffff".to_owned()),
    }))
}
