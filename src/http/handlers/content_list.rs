use std::collections::BTreeMap;

use laravel::db::{Condition, Order};
use serde_json::{Value, json};

use crate::localization;
use crate::models::behaviours::{
    Content, HasPublishing, PublishingStatus, UNPUBLISH_AT, pick_translation, unpublish_text,
};
use crate::models::{Category, ContentStatus, Slug, Translation};
use crate::services::content_actions::status_json;
use crate::services::content_drafts::{UNPUBLISHED_CHANGES, with_draft};

const COMING_DOWN: &str = "ending";

pub fn sort_direction(direction: &str) -> &'static str {
    if direction == "asc" { "asc" } else { "desc" }
}

pub async fn titles<C: Content>(ids: &[i64]) -> laravel::Result<BTreeMap<i64, String>> {
    let locale = localization::current_locale();
    let mut rows: BTreeMap<i64, Vec<Translation>> = BTreeMap::new();

    for row in Translation::query()
        .filter(
            Translation::translatable_type.eq(C::translatable())
                & Translation::translatable_id.is_in(ids.to_vec())
                & Translation::key.eq("title"),
        )
        .get()
        .await?
    {
        rows.entry(row.translatable_id).or_default().push(row);
    }

    Ok(rows
        .into_iter()
        .map(|(id, rows)| {
            let title = pick_translation(&rows, "title", &locale)
                .and_then(|row| row.body.clone())
                .unwrap_or_default();
            (id, title)
        })
        .collect())
}

pub async fn slugs<C: Content>(ids: &[i64]) -> laravel::Result<BTreeMap<i64, String>> {
    let locale = localization::current_locale();

    Ok(Slug::query()
        .filter(
            Slug::sluggable_type.eq(C::sluggable())
                & Slug::sluggable_id.is_in(ids.to_vec())
                & Slug::locale.eq(locale.as_str()),
        )
        .get()
        .await?
        .into_iter()
        .map(|slug| (slug.sluggable_id, slug.slug))
        .collect())
}

pub async fn category_options() -> laravel::Result<Vec<Value>> {
    let locale = localization::current_locale();
    let ids: Vec<i64> = Category::query()
        .get()
        .await?
        .into_iter()
        .map(|category| category.id)
        .collect();
    let mut rows: BTreeMap<i64, Vec<Translation>> = BTreeMap::new();

    if !ids.is_empty() {
        for row in Translation::query()
            .filter(
                Translation::translatable_type.eq(laravel::model::MorphType::of::<Category>())
                    & Translation::translatable_id.is_in(ids.clone())
                    & Translation::key.eq("name"),
            )
            .get()
            .await?
        {
            rows.entry(row.translatable_id).or_default().push(row);
        }
    }

    let mut options: Vec<(String, i64)> = ids
        .into_iter()
        .map(|id| {
            let name = rows
                .get(&id)
                .and_then(|rows| pick_translation(rows, "name", &locale))
                .and_then(|row| row.body.clone())
                .unwrap_or_default();
            (name, id)
        })
        .collect();
    options.sort_by_key(|(name, _)| name.to_lowercase());

    Ok(options
        .into_iter()
        .map(|(name, id)| json!({ "id": id, "name": name }))
        .collect())
}

pub async fn locale_options() -> laravel::Result<Vec<Value>> {
    if !localization::is_multilingual().await? {
        return Ok(Vec::new());
    }

    Ok(localization::active_locales()
        .await
        .iter()
        .map(|locale| json!({ "code": locale.code, "name": locale.name }))
        .collect())
}

pub async fn statuses() -> Vec<Value> {
    let mut statuses = Vec::new();
    for status in [
        PublishingStatus::Draft,
        PublishingStatus::Published,
        PublishingStatus::Private,
        PublishingStatus::Scheduled,
    ] {
        statuses.push(status_json(status).await);
    }
    statuses
}

pub async fn list_statuses() -> Vec<Value> {
    let mut statuses = statuses().await;
    statuses.push(json!({
        "value": COMING_DOWN,
        "label": localization::t("Coming down").await,
        "color": "green",
    }));
    statuses.push(status_json(PublishingStatus::Ended).await);
    statuses.push(json!({
        "value": "changes",
        "label": localization::t(UNPUBLISHED_CHANGES).await,
        "color": "amber",
    }));
    statuses
}

fn live<C: HasPublishing>() -> Condition {
    C::status_column().eq(ContentStatus::Published)
        & (C::published_at_column().is_null() | C::published_at_column().is_past())
        & C::not_ended()
}

pub fn soonest_first<C: HasPublishing>(status: &str) -> Option<Order> {
    match status {
        "scheduled" => Some(C::published_at_column().asc()),
        COMING_DOWN => Some(C::metadata_column().path(UNPUBLISH_AT).asc()),
        _ => None,
    }
}

pub fn publishing_date<C: HasPublishing>(content: &C) -> Option<Value> {
    let (kind, at) = match content.computed_status() {
        PublishingStatus::Scheduled => ("starts", content.published_at()?),
        PublishingStatus::Published => ("ends", content.unpublish_at()?),
        PublishingStatus::Ended => ("ended", content.unpublish_at()?),
        PublishingStatus::Draft | PublishingStatus::Private => return None,
    };

    Some(json!({ "kind": kind, "at": unpublish_text(at) }))
}

pub fn status_filter<C: HasPublishing>(status: &str) -> Option<Condition> {
    match status {
        "scheduled" => Some(
            C::status_column().eq(ContentStatus::Published) & C::published_at_column().is_future() & C::not_ended(),
        ),
        "draft" => Some(C::status_column().eq(ContentStatus::Draft)),
        "published" => Some(live::<C>()),
        COMING_DOWN => Some(live::<C>() & C::metadata_column().path(UNPUBLISH_AT).is_not_null()),
        "ended" => Some(C::status_column().eq(ContentStatus::Published) & C::ended()),
        "changes" => Some(with_draft::<C>()),
        "private" => Some(C::status_column().eq(ContentStatus::Private)),
        _ => None,
    }
}

pub async fn counted(count: usize, none: &str, one: &str, many: &str, category: &str) -> String {
    let template = match count {
        0 => none,
        1 => one,
        _ => many,
    };

    localization::t(template)
        .await
        .replace(":count", &count.to_string())
        .replace(":category", category)
}

pub async fn deleted(name: &str) -> String {
    localization::t_with("“:name” deleted.", &[("name", name)]).await
}

pub async fn with_kept_copies(message: String, copies: usize) -> String {
    let kept = counted(
        copies,
        "",
        ":count page keeps a copy of a linked block.",
        ":count pages keep a copy of a linked block.",
        "",
    )
    .await;

    format!("{message} {kept}").trim().to_owned()
}
