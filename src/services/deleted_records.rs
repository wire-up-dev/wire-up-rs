use std::collections::{BTreeMap, HashSet};

use laravel::db::{self, Condition};
use laravel::model::{create, update};
use laravel::prelude::ToSpan;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::localization;
use crate::models::behaviours::{
    Content, DELETED_SOURCE, HasCategories, HasRevisions, HasSlugs, normalize_snapshot, snapshot_hash, truthy,
    userstamps,
};
use crate::models::{
    Block, Category, ContentStatus, Locale, Media, Mediable, Record, RecordType, Revision, Translation, User, field_key,
};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::{revision_history, viewer_clock};

pub const DAYS_KEPT: i64 = 30;
const DETAILS: &str = "record";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IncomingLink {
    pub record_id: i64,
    pub field: String,
    pub position: usize,
}

#[derive(Debug, Serialize, Deserialize)]
struct Details {
    record_type_id: i64,
    status: ContentStatus,
    published_at: Option<Timestamp>,
    stock: Option<u32>,
    metadata: Option<Value>,
    created_by: Option<i64>,
    updated_by: Option<i64>,
    created_at: Timestamp,
    updated_at: Timestamp,
    links: Vec<IncomingLink>,
}

#[derive(Debug, Deserialize)]
struct KeptBlock {
    id: i64,
    r#type: String,
    content: Value,
}

#[derive(Debug, Deserialize)]
struct KeptMedia {
    media_id: i64,
    role: Option<String>,
    locale: String,
    position: u16,
    crop: Option<Value>,
    metadata: Option<Value>,
}

type Texts = BTreeMap<String, String>;

fn deleted() -> Condition {
    Revision::revisionable_type.eq(Record::revisionable()) & Revision::source.eq(DELETED_SOURCE)
}

fn of_type(record_type: &RecordType) -> Condition {
    deleted()
        & Revision::content
            .path(format!("{DETAILS}->record_type_id"))
            .eq(record_type.id)
}

fn of_record(id: i64) -> Condition {
    Revision::revisionable_type.eq(Record::revisionable()) & Revision::revisionable_id.eq(id)
}

pub async fn keep(record: &Record, links: Vec<IncomingLink>) -> laravel::Result<()> {
    let mut content = record.revision_snapshot().await?;
    content[DETAILS] = serde_json::to_value(Details {
        record_type_id: record.record_type_id,
        status: record.status,
        published_at: record.published_at,
        stock: record.stock,
        metadata: record.metadata.clone(),
        created_by: record.created_by,
        updated_by: record.updated_by,
        created_at: record.created_at,
        updated_at: record.updated_at,
        links,
    })?;
    let content = normalize_snapshot(content);

    create!(Revision {
        revisionable_type: Record::revisionable(),
        revisionable_id: record.id,
        user_id: userstamps::acting_user_id(),
        source: DELETED_SOURCE,
        hash: snapshot_hash(&content)?,
        content,
        created_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(())
}

pub async fn is_kept(id: i64) -> laravel::Result<bool> {
    Revision::query().filter(deleted() & of_record(id)).exists().await
}

pub async fn all() -> laravel::Result<Vec<Revision>> {
    Revision::query().filter(deleted()).order_by(Revision::id).get().await
}

pub async fn count(record_type: &RecordType) -> laravel::Result<u64> {
    Revision::query().filter(of_type(record_type)).count().await
}

fn text_in<'a>(content: &'a Value, locale: &str) -> Option<&'a str> {
    content["title"][locale].as_str().filter(|title| !title.is_empty())
}

pub fn title(revision: &Revision) -> String {
    let content = &revision.content;

    text_in(content, &localization::current_locale())
        .or_else(|| text_in(content, &localization::default_locale()))
        .or_else(|| {
            content["title"]
                .as_object()?
                .values()
                .filter_map(Value::as_str)
                .find(|title| !title.is_empty())
        })
        .unwrap_or_default()
        .to_owned()
}

fn days_left(deleted_at: Timestamp) -> i64 {
    let hours_left = DAYS_KEPT * 24 - (laravel::now().timestamp().as_second() - deleted_at.as_second()) / 3600;

    ((hours_left + 23) / 24).clamp(0, DAYS_KEPT)
}

pub async fn list(record_type: &RecordType, viewer: &User, per_page: u64) -> laravel::Result<Value> {
    let paginator = Revision::query()
        .filter(of_type(record_type))
        .latest(Revision::id)
        .paginate(per_page)
        .await?
        .with_query_string();
    let mut rows = Vec::new();
    for revision in paginator.items() {
        rows.push(json!({
            "id": revision.revisionable_id,
            "title": title(revision),
            "deleted_at": revision.created_at.map(viewer_clock::shown),
            "deleted_by": revision_history::author_name(revision.user_id, viewer).await?,
            "days_left": revision.created_at.map_or(0, days_left),
        }));
    }
    let mut page = serde_json::to_value(paginator.map(|revision| revision.id))?;
    page["data"] = Value::Array(rows);

    Ok(page)
}

fn part<T: for<'de> Deserialize<'de>>(content: &Value, key: &str) -> laravel::Result<T> {
    Ok(serde_json::from_value(content[key].clone())?)
}

pub async fn restore(record_type: &RecordType, id: i64) -> laravel::Result<Option<Record>> {
    db::transaction(async |_| {
        let Some(revision) = Revision::query()
            .filter(of_type(record_type) & of_record(id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(None);
        };
        let content = &revision.content;
        let details: Details = part(content, DETAILS)?;
        let users: Vec<i64> = User::query()
            .filter(
                User::id.is_in(
                    [details.created_by, details.updated_by]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>(),
                ),
            )
            .pluck(User::id)
            .await?;
        let known = |user: Option<i64>| user.filter(|user| users.contains(user));

        let record = userstamps::without_userstamps(async {
            create!(Record {
                id,
                record_type_id: details.record_type_id,
                data: Some(content["data"].clone()),
                stock: details.stock,
                metadata: details.metadata.clone(),
                status: details.status,
                published_at: details.published_at,
                created_by: known(details.created_by),
                updated_by: known(details.updated_by),
                created_at: details.created_at,
                updated_at: details.updated_at,
            })
            .await
        })
        .await?;

        restore_owned(&record, content).await?;
        restore_links(record_type, id, &details.links).await?;
        Revision::query().filter(deleted() & of_record(id)).delete().await?;
        entry(ActivityEvent::RecordRestored)
            .subject("record", id, &title(&revision))
            .properties(json!({ "type": record_type.key }))
            .record()
            .await;

        Ok(Some(record))
    })
    .await
}

async fn restore_owned(record: &Record, content: &Value) -> laravel::Result<()> {
    let locales: HashSet<String> = Locale::query().pluck(Locale::code).await?.into_iter().collect();

    for key in ["title", "description"] {
        for (locale, body) in part::<Texts>(content, key)? {
            if locales.contains(&locale) {
                create!(Translation {
                    translatable_type: Record::translatable(),
                    translatable_id: record.id,
                    key,
                    locale,
                    body: Some(body),
                })
                .await?;
            }
        }
    }

    let mut slugs: Texts = part(content, "slugs")?;
    slugs.retain(|locale, _| locales.contains(locale));
    record.update_slugs(&slugs).await?;

    for (position, block) in part::<Vec<KeptBlock>>(content, "blocks")?.into_iter().enumerate() {
        create!(Block {
            id: block.id,
            blockable_type: Record::blockable(),
            blockable_id: record.id,
            r#type: block.r#type,
            position: u32::try_from(position).unwrap_or(u32::MAX),
            content: Some(block.content),
        })
        .await?;
    }

    let media: Vec<KeptMedia> = part(content, "media")?;
    let existing: HashSet<i64> = Media::query()
        .filter(Media::id.is_in(media.iter().map(|item| item.media_id).collect::<Vec<_>>()))
        .pluck(Media::id)
        .await?
        .into_iter()
        .collect();
    for item in media {
        if existing.contains(&item.media_id) && locales.contains(&item.locale) {
            create!(Mediable {
                media_id: item.media_id,
                mediable_type: Record::media_owner(),
                mediable_id: record.id,
                role: item.role,
                locale: item.locale,
                position: item.position,
                crop: item.crop,
                metadata: item.metadata,
            })
            .await?;
        }
    }

    let categories: Vec<i64> = Category::query()
        .filter(Category::id.is_in(part::<Vec<i64>>(content, "categories")?))
        .pluck(Category::id)
        .await?;

    record.attach_categories(&categories).await
}

async fn restore_links(record_type: &RecordType, id: i64, links: &[IncomingLink]) -> laravel::Result<()> {
    let fields = RecordType::relationships_to(&record_type.key).await?;

    for link in links {
        let Some(linking) = Record::find(link.record_id).await? else {
            continue;
        };
        let Some((_, field)) = fields
            .iter()
            .find(|(linking_type, field)| linking_type.id == linking.record_type_id && field_key(field) == link.field)
        else {
            continue;
        };

        let mut data: Map<String, Value> = linking
            .data
            .as_ref()
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut ids = match data.get(&link.field) {
            Some(Value::Array(ids)) => ids.clone(),
            _ => Vec::new(),
        };
        if !ids.is_empty() && !field.get("multiple").is_some_and(truthy) {
            continue;
        }
        ids.insert(link.position.min(ids.len()), json!(id));
        data.insert(link.field.clone(), Value::Array(ids));

        update!(Record::query().filter(Record::id.eq(linking.id)) {
            data: Some(Value::Object(data)),
        })
        .await?;
    }

    Ok(())
}

pub async fn purge(record_type: &RecordType, id: i64) -> laravel::Result<bool> {
    let Some(revision) = Revision::query()
        .filter(of_type(record_type) & of_record(id))
        .first()
        .await?
    else {
        return Ok(false);
    };

    Revision::query().filter(of_record(id)).delete().await?;
    entry(ActivityEvent::RecordPurged)
        .subject("record", id, &title(&revision))
        .properties(json!({ "type": record_type.key }))
        .record()
        .await;

    Ok(true)
}

pub async fn prune() -> laravel::Result<u64> {
    let cutoff = laravel::now().timestamp() - (DAYS_KEPT * 24).hours();
    let expired: Vec<i64> = Revision::query()
        .filter(deleted() & Revision::created_at.lt(cutoff))
        .pluck(Revision::revisionable_id)
        .await?;

    for id in &expired {
        Revision::query().filter(of_record(*id)).delete().await?;
    }

    Ok(expired.len() as u64)
}

pub fn without_deleted(rows: Vec<Map<String, Value>>) -> Vec<Map<String, Value>> {
    let owner = |row: &Map<String, Value>| (row["revisionable_type"].to_string(), row["revisionable_id"].to_string());
    let gone: HashSet<(String, String)> = rows
        .iter()
        .filter(|row| row["source"] == DELETED_SOURCE)
        .map(owner)
        .collect();

    rows.into_iter().filter(|row| !gone.contains(&owner(row))).collect()
}
