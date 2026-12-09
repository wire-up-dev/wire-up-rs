use laravel::auth::Auth;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::content_list::titles;
use crate::localization;
use crate::models::behaviours::{HasPublishing, HasTranslations};
use crate::models::{Record, RecordType, User};
use crate::services::content_actions::status_json;
use crate::services::media_urls::media_image_url;
use crate::services::record_field_text;
use crate::services::site_search_query::matching_search;

const PER_PAGE: u64 = 20;
const EMPTY_COLUMN: &str = "—";

#[laravel::query]
pub struct RecordLibraryQuery {
    #[default]
    r#type: i64,
    #[default]
    search: String,
    #[default]
    offset: u64,
    #[default]
    exclude: i64,
    #[default]
    ids: String,
}

async fn visible_type(auth: &Auth<User>, id: i64) -> laravel::Result<RecordType> {
    let user = auth.user().await?.ok_or_else(|| laravel::abort(403))?;
    let record_type = RecordType::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let may_see = user.may(&format!("records.{}.view", record_type.key)).await?
        || (!record_type.admin_only && user.may("pages.edit").await?);

    if may_see {
        Ok(record_type)
    } else {
        Err(laravel::abort(403))
    }
}

async fn summaries(record_type: &RecordType, records: &[Record]) -> laravel::Result<Vec<Value>> {
    let ids: Vec<i64> = records.iter().map(|record| record.id).collect();
    let titles = titles::<Record>(&ids).await?;
    let column_fields = record_type.index_column_fields();
    let untitled = localization::t("Untitled").await;
    let mut items = Vec::with_capacity(records.len());

    for record in records {
        let mut details = Vec::new();
        for field in &column_fields {
            let value = record_field_text::column(record, record_type, field, false).await?;
            if !value.is_empty() && value != EMPTY_COLUMN {
                details.push(value);
            }
        }
        let thumbnail = if record_type.has_image_field() {
            record
                .primary_image(record_type)
                .await?
                .map(|item| media_image_url(&item, 200))
        } else {
            None
        };
        let title = titles.get(&record.id).cloned().unwrap_or_default();

        items.push(json!({
            "id": record.id.to_string(),
            "title": if title.is_empty() { untitled.clone() } else { title },
            "thumbnail": thumbnail,
            "details": details.join(" · "),
            "status": status_json(record.computed_status()).await,
        }));
    }

    Ok(items)
}

pub async fn index(auth: Auth<User>, Query(filters): Query<RecordLibraryQuery>) -> laravel::Result<Json<Value>> {
    let record_type = visible_type(&auth, filters.r#type).await?;
    let name = record_type.display_name().await?;

    if !filters.ids.trim().is_empty() {
        let ids: Vec<i64> = filters.ids.split(',').filter_map(|id| id.trim().parse().ok()).collect();
        let found = Record::query()
            .filter(Record::id.is_in(ids.clone()) & Record::record_type_id.eq(record_type.id))
            .get()
            .await?;
        let ordered: Vec<Record> = ids
            .iter()
            .filter_map(|id| found.iter().find(|record| record.id == *id).cloned())
            .collect();

        return Ok(Json(json!({
            "name": name,
            "items": summaries(&record_type, &ordered).await?,
            "has_more": false,
        })));
    }

    let mut query = Record::query().filter(Record::record_type_id.eq(record_type.id));
    if filters.exclude > 0 {
        query = query.filter(Record::id.ne(filters.exclude));
    }
    let search = filters.search.trim();
    if !search.is_empty() {
        query = query.filter(matching_search(search, &record_type));
    }

    let total = query.clone().count().await?;
    let records = Record::order_by_translation(query, "title", false)
        .offset(filters.offset)
        .limit(PER_PAGE)
        .get()
        .await?;
    let shown = filters.offset + records.len() as u64;

    Ok(Json(json!({
        "name": name,
        "items": summaries(&record_type, &records).await?,
        "has_more": shown < total,
    })))
}
