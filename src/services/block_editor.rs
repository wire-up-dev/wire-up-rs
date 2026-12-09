use laravel::str::Str;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::blocks::BlockType;
use crate::localization;
use crate::models::behaviours::{BlockInput, HasBlocks};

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
    Ok(content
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
        .collect())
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

pub async fn check_blocks(errors: &mut InvalidInput, blocks: &[Value]) -> Vec<BlockInput> {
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
            let mut anchor = content.get("anchor").and_then(Value::as_str).unwrap_or_default().slug();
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

    inputs
}
