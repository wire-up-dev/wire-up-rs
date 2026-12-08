use laravel::db::{self, Condition, col};
use laravel::pagination::Paginator;
use serde_json::Value;

use crate::models::behaviours::Content;
use crate::models::{HasCategories, HasPublishing, Record, RecordType, is_numeric};

pub async fn resolve(content: &Value, current: Option<&Record>) -> laravel::Result<Vec<Record>> {
    let Some(record_type_id) = record_type_id(content, current).await? else {
        return Ok(Vec::new());
    };

    if source(content) == "manual" {
        return manual_collection(record_type_id, content).await;
    }

    let limit = content_int(content, "limit").unwrap_or(12).clamp(1, 100);
    let Some(condition) = base_condition(record_type_id, content, current).await? else {
        return Ok(Vec::new());
    };

    Record::query()
        .filter(condition)
        .order_by(Record::published_at.desc())
        .limit(limit.unsigned_abs())
        .get()
        .await
}

pub async fn paginate(
    content: &Value,
    per_page: u64,
    page: u64,
    current: Option<&Record>,
) -> laravel::Result<Paginator<Record>> {
    let per_page = per_page.clamp(1, 500);
    let page = page.max(1);
    let empty = || Paginator::new(Vec::new(), 0, per_page, page).with_query_string();

    let Some(record_type_id) = record_type_id(content, current).await? else {
        return Ok(empty());
    };

    if source(content) == "manual" {
        let all = manual_collection(record_type_id, content).await?;
        let total = all.len() as u64;
        let skip = usize::try_from((page - 1).saturating_mul(per_page)).unwrap_or(usize::MAX);
        let items = all
            .into_iter()
            .skip(skip)
            .take(usize::try_from(per_page).unwrap_or(usize::MAX))
            .collect();

        return Ok(Paginator::new(items, total, per_page, page).with_query_string());
    }

    let Some(condition) = base_condition(record_type_id, content, current).await? else {
        return Ok(empty());
    };

    Ok(Record::query()
        .filter(condition)
        .order_by(Record::published_at.desc())
        .paginate(per_page)
        .page(page)
        .await?
        .with_query_string())
}

pub fn source(content: &Value) -> &'static str {
    match content.get("source").and_then(Value::as_str) {
        Some("manual") => "manual",
        Some("category") => "category",
        Some("related") => "related",
        _ => "latest",
    }
}

pub fn content_int(content: &Value, key: &str) -> Option<i64> {
    let value = content.get(key)?;
    if !is_numeric(value) {
        return None;
    }

    Some(match value {
        Value::Number(number) => number
            .as_i64()
            .unwrap_or_else(|| number.as_f64().map_or(0, |number| number as i64)),
        Value::String(text) => text.trim().parse::<f64>().map_or(0, |number| number as i64),
        _ => 0,
    })
}

async fn record_type_id(content: &Value, current: Option<&Record>) -> laravel::Result<Option<i64>> {
    let requested = if source(content) == "related" {
        let Some(current) = current else {
            return Ok(None);
        };
        content_int(content, "recordTypeId").or(Some(current.record_type_id))
    } else {
        content_int(content, "recordTypeId")
    };

    let Some(requested) = requested else {
        return Ok(None);
    };

    let exists = RecordType::query()
        .filter(RecordType::id.eq(requested) & RecordType::admin_only.eq(false))
        .exists()
        .await?;

    Ok(exists.then_some(requested))
}

async fn base_condition(
    record_type_id: i64,
    content: &Value,
    current: Option<&Record>,
) -> laravel::Result<Option<Condition>> {
    let mut condition = Record::record_type_id.eq(record_type_id) & Record::published_in_locale(None).await?;

    if source(content) == "related"
        && let Some(current) = current
    {
        condition &= Record::id.ne(current.id);
        let category_ids = current.category_ids().await?;
        if !category_ids.is_empty() {
            condition &= Record::id.is_in(records_in_categories(category_ids).await?);
        }
    }

    if source(content) == "category" {
        let Some(category_id) = content_int(content, "categoryId") else {
            return Ok(None);
        };
        condition &= Record::id.is_in(records_in_categories(vec![category_id]).await?);
    }

    Ok(Some(condition))
}

async fn records_in_categories(category_ids: Vec<i64>) -> laravel::Result<Vec<i64>> {
    db::table("categorizables")
        .filter(col("categorizable_type").eq(Record::categorizable().name()) & col("category_id").is_in(category_ids))
        .pluck("categorizable_id")
        .await
}

async fn manual_collection(record_type_id: i64, content: &Value) -> laravel::Result<Vec<Record>> {
    let ids: Vec<i64> = match content.get("recordIds") {
        Some(Value::Array(items)) => items.iter().filter_map(id_of).collect(),
        Some(Value::Object(items)) => items.values().filter_map(id_of).collect(),
        Some(Value::Null) | None => Vec::new(),
        Some(value) => id_of(value).into_iter().collect(),
    };

    if ids.is_empty() {
        return Ok(Vec::new());
    }

    let mut records = Record::query()
        .filter(
            Record::record_type_id.eq(record_type_id)
                & Record::published_in_locale(None).await?
                & Record::id.is_in(ids.clone()),
        )
        .get()
        .await?;
    records.sort_by_key(|record| ids.iter().position(|id| *id == record.id));

    Ok(records)
}

fn id_of(value: &Value) -> Option<i64> {
    let id = match value {
        Value::Number(number) => number
            .as_i64()
            .unwrap_or_else(|| number.as_f64().map_or(0, |number| number as i64)),
        Value::String(text) => text.trim().parse().unwrap_or(0),
        Value::Bool(true) => 1,
        _ => 0,
    };

    (id != 0).then_some(id)
}
