use std::collections::BTreeMap;

use laravel::str::Str;
use serde_json::Value;

use crate::localization;
use crate::models::behaviours::strip_tags;
use crate::models::{
    DURATION_FIELD, Field, FieldType, HasMedia, HasTranslations, Record, RecordType, field_key, field_type, is_numeric,
    is_translatable,
};
use crate::services::record_view::parse_date;
use crate::services::site_settings::SiteSettings;

pub const EMPTY: &str = "—";

pub async fn linked_titles(records: &[Record], field: &Field) -> laravel::Result<BTreeMap<i64, String>> {
    let mut ids: Vec<i64> = records.iter().flat_map(|record| record.linked_ids(field)).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(BTreeMap::new());
    }

    let type_key = field.get("record_type").and_then(Value::as_str).unwrap_or_default();
    let type_ids: Vec<i64> = RecordType::query()
        .filter(RecordType::key.eq(type_key))
        .get()
        .await?
        .into_iter()
        .map(|record_type| record_type.id)
        .collect();
    if type_ids.is_empty() {
        return Ok(BTreeMap::new());
    }

    let found: Vec<i64> = Record::query()
        .filter(Record::id.is_in(ids) & Record::record_type_id.is_in(type_ids))
        .get()
        .await?
        .into_iter()
        .map(|record| record.id)
        .collect();
    let mut titles = crate::http::handlers::content_list::titles::<Record>(&found).await?;
    for id in found {
        titles.entry(id).or_default();
    }

    Ok(titles)
}

pub fn relationship_column(record: &Record, field: &Field, titles: &BTreeMap<i64, String>) -> String {
    let joined = record
        .linked_ids(field)
        .iter()
        .filter_map(|id| titles.get(id))
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");

    if joined.is_empty() {
        EMPTY.to_owned()
    } else {
        joined.limit(60)
    }
}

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
            let settings = SiteSettings::current().await?;

            if published_only {
                settings.local_money(&amount).await?
            } else {
                settings.format_money(&amount).await?
            }
        }
        Some(FieldType::Date | FieldType::Datetime) => {
            let Some(date) = parse_date(&value) else {
                return Ok(text.limit(60));
            };
            let locale = localization::current_locale();
            let with_time = kind == Some(FieldType::Datetime);

            match (published_only, with_time) {
                (true, true) => format!("{} · {}", date.long_date(&locale).await, date.time(&locale)),
                (true, false) => date.long_date(&locale).await,
                (false, true) => format!("{}, {}", date.short_date(), date.time(&locale)),
                (false, false) => date.short_date(),
            }
        }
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
        Value::String(text) => text.trim().parse().unwrap_or_default(),
        _ => value.as_f64().unwrap_or_default(),
    }
}

pub async fn export(record: &Record, field: &Field) -> laravel::Result<String> {
    let kind = field_type(field);
    let key = field_key(field);

    if kind == Some(FieldType::Relationship) {
        let mut titles = Vec::new();
        for linked in record.linked_records(field, false).await? {
            titles.push(linked.translation("title").await?);
        }

        return Ok(titles.join("; "));
    }

    if kind.is_some_and(FieldType::is_media) {
        let mut names: Vec<String> = Vec::new();
        let mut items: Vec<_> = record
            .mediable_rows()
            .await?
            .into_iter()
            .filter(|item| item.role.as_deref() == Some(key.as_str()))
            .collect();
        items.sort_by_key(|item| item.position);
        for item in items {
            let name = item
                .media
                .filename
                .clone()
                .unwrap_or_else(|| item.media.source.rsplit('/').next().unwrap_or_default().to_owned());
            if !names.contains(&name) {
                names.push(name);
            }
        }

        return Ok(names.join("; "));
    }

    let value = match record.field_value(&key, is_translatable(field)) {
        Some(Value::Array(items)) => return Ok(scalars(&items).join("; ")),
        Some(Value::Object(items)) => {
            return Ok(scalars(&items.values().cloned().collect::<Vec<_>>()).join("; "));
        }
        Some(value) => value,
        None => return Ok(String::new()),
    };

    if !matches!(value, Value::String(_) | Value::Number(_) | Value::Bool(_)) || value.as_str() == Some("") {
        return Ok(String::new());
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
        Some(FieldType::Datetime) => text.replace('T', " "),
        Some(FieldType::RichText) => strip_tags(&space_after_blocks(&text)).squish(),
        _ => text,
    })
}

fn space_after_blocks(html: &str) -> String {
    const CLOSERS: [&str; 10] = [
        "/p",
        "/div",
        "/li",
        "/h1",
        "/h2",
        "/h3",
        "/h4",
        "/h5",
        "/h6",
        "/blockquote",
    ];
    let mut output = String::with_capacity(html.len());
    let mut rest = html;

    while let Some(start) = rest.find('<') {
        let Some(length) = rest[start..].find('>') else {
            break;
        };
        let tag = &rest[start..=start + length];
        output.push_str(&rest[..=start + length]);

        let name = tag[1..tag.len() - 1]
            .trim()
            .trim_end_matches('/')
            .trim()
            .to_ascii_lowercase();
        if CLOSERS.contains(&name.as_str()) || name == "br" {
            output.push(' ');
        }

        rest = &rest[start + length + 1..];
    }

    output.push_str(rest);
    output
}
