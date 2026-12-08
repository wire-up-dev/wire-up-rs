use laravel::str::Str;
use serde_json::Value;

use crate::localization;
use crate::models::behaviours::strip_tags;
use crate::models::{
    DURATION_FIELD, Field, FieldType, HasMedia, HasTranslations, Record, RecordType, field_key, field_type, is_numeric,
    is_translatable,
};
use crate::services::site_settings::SiteSettings;

pub const EMPTY: &str = "—";

pub async fn column(
    record: &Record,
    record_type: &RecordType,
    field: &Field,
    published_only: bool,
) -> laravel::Result<String> {
    let kind = field_type(field);
    let key = field_key(field);

    if kind == Some(FieldType::Relationship) {
        let mut titles = Vec::new();
        for linked in record.linked_records(field, published_only).await? {
            titles.push(linked.translation("title").await?);
        }
        let titles = titles.join(", ");

        return Ok(if titles.is_empty() {
            EMPTY.to_owned()
        } else {
            titles.limit(60)
        });
    }

    if kind.is_some_and(FieldType::is_media) {
        let count = record
            .mediable_rows()
            .await?
            .iter()
            .filter(|item| item.role.as_deref() == Some(key.as_str()))
            .count();

        return Ok(count.to_string());
    }

    let value = match record.field_value(&key, is_translatable(field)) {
        Some(Value::Array(items)) => Value::String(scalars(&items).join(", ")),
        Some(Value::Object(items)) => Value::String(scalars(&items.values().cloned().collect::<Vec<_>>()).join(", ")),
        Some(value) => value,
        None => Value::Null,
    };

    if value.is_null() || value.as_str() == Some("") {
        return Ok(EMPTY.to_owned());
    }

    if key == DURATION_FIELD && record_type.bookable && is_numeric(&value) {
        let minutes = number(&value).trunc().to_string();
        return Ok(localization::t_with(":count min", &[("count", &minutes)]).await);
    }

    let text = text_of(&value);

    Ok(match kind {
        Some(FieldType::Boolean) => {
            localization::t(if crate::models::behaviours::truthy(&value) {
                "Yes"
            } else {
                "No"
            })
            .await
        }
        Some(FieldType::Money) => {
            let amount = if is_numeric(&value) { value } else { Value::Null };
            SiteSettings::current().await?.format_money(&amount).await?
        }
        Some(FieldType::Date) => text.chars().take(10).collect(),
        Some(FieldType::Datetime) => text.replace('T', " ").chars().take(16).collect(),
        Some(FieldType::RichText) => strip_tags(&text).squish().limit(60),
        _ => text.limit(60),
    })
}

fn scalars(items: &[Value]) -> Vec<String> {
    items
        .iter()
        .filter(|item| matches!(item, Value::String(_) | Value::Number(_) | Value::Bool(_)))
        .map(text_of)
        .collect()
}

pub fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(true) => "1".to_owned(),
        _ => String::new(),
    }
}

fn number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => text.trim().parse().unwrap_or_default(),
        _ => 0.0,
    }
}
