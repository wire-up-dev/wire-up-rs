use std::collections::BTreeMap;

use laravel::db::{self, Json};
use laravel::model::{MorphType, create, update};
use serde_json::{Value, json};

use crate::models::{Record, RecordType, Role, Slug, Translatable, Translation};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::deleted_records;
use crate::services::editor_media::make_documents_private;
use crate::services::redirects;
use crate::services::site_importer::grant_record_type_abilities;
use crate::services::text_slug;

pub const RESERVED_PREFIXES: [&str; 18] = [
    "admin",
    "account",
    "login",
    "logout",
    "register",
    "forgot-password",
    "reset-password",
    "verify-email",
    "img",
    "robots.txt",
    "sitemap.xml",
    "llms.txt",
    "llms-full.txt",
    "category",
    "cart",
    "checkout",
    "stripe",
    "mcp",
];

pub const RESERVED_FIELD_KEYS: [&str; 6] = ["title", "description", "slug", "status", "published_at", "og_image"];

#[derive(Clone, Debug, PartialEq)]
pub struct Attributes {
    pub slug_prefix: String,
    pub icon: String,
    pub name: String,
    pub breadcrumbs: bool,
    pub has_detail_page: bool,
    pub has_index_page: bool,
    pub sellable: bool,
    pub bookable: bool,
    pub admin_only: bool,
    pub fields: Value,
    pub position: u32,
}

impl Attributes {
    fn settled(mut self) -> Self {
        if self.admin_only {
            self.breadcrumbs = false;
            self.has_detail_page = false;
            self.has_index_page = false;
            self.sellable = false;
            self.bookable = false;
        }
        if self.bookable {
            self.sellable = false;
        }

        self
    }

    fn of(record_type: &RecordType) -> Self {
        Self {
            slug_prefix: record_type.slug_prefix.clone(),
            icon: record_type.icon.clone(),
            name: record_type.name.clone(),
            breadcrumbs: record_type.breadcrumbs,
            has_detail_page: record_type.has_detail_page,
            has_index_page: record_type.has_index_page,
            sellable: record_type.sellable,
            bookable: record_type.bookable,
            admin_only: record_type.admin_only,
            fields: record_type.fields.clone().unwrap_or_else(|| json!([])),
            position: record_type.position,
        }
    }
}

fn names_query(record_type_id: i64) -> laravel::db::Condition {
    Translation::translatable_type.eq(MorphType::<Translatable>::of::<RecordType>())
        & Translation::translatable_id.eq(record_type_id)
        & Translation::key.eq("name")
}

pub async fn name_translations(record_type_id: i64) -> laravel::Result<BTreeMap<String, String>> {
    Ok(Translation::query()
        .filter(names_query(record_type_id))
        .get()
        .await?
        .into_iter()
        .map(|translation| (translation.locale, translation.body.unwrap_or_default()))
        .collect())
}

pub async fn sync_name_translations(record_type_id: i64, names: &BTreeMap<String, String>) -> laravel::Result<()> {
    for (locale, name) in names {
        let name = name.trim();
        let scope = names_query(record_type_id) & Translation::locale.eq(locale.as_str());

        if name.is_empty() {
            Translation::query().filter(scope).delete().await?;
        } else {
            Translation::update_or_create(scope, create!(Translation { body: name, .. })).await?;
        }
    }

    Ok(())
}

pub async fn unique_key(base: &str) -> laravel::Result<String> {
    let base = if base.is_empty() { "type" } else { base };
    let mut key = base.to_owned();
    let mut counter = 1;

    while RecordType::query()
        .filter(RecordType::key.eq(key.as_str()))
        .exists()
        .await?
    {
        key = format!("{base}_{counter}");
        counter += 1;
    }

    Ok(key)
}

pub fn key_base(key: &str, name: &str) -> String {
    if key.is_empty() {
        text_slug::slug_with(name, "_")
    } else {
        key.to_owned()
    }
}

pub async fn create(key: &str, attributes: Attributes) -> laravel::Result<RecordType> {
    let attributes = attributes.settled();
    let record_type = create!(RecordType {
        key,
        slug_prefix: attributes.slug_prefix.as_str(),
        icon: attributes.icon.as_str(),
        name: attributes.name.as_str(),
        fields: Some(attributes.fields.clone()),
        breadcrumbs: attributes.breadcrumbs,
        has_detail_page: attributes.has_detail_page,
        has_index_page: attributes.has_index_page,
        sellable: attributes.sellable,
        bookable: attributes.bookable,
        admin_only: attributes.admin_only,
        position: attributes.position,
    })
    .await?;

    grant_record_type_abilities().await?;
    redirects::release_prefix(&record_type.slug_prefix).await?;
    record(ActivityEvent::RecordTypeCreated, &record_type).await;

    Ok(record_type)
}

pub async fn update(mut record_type: RecordType, attributes: Attributes) -> laravel::Result<(RecordType, usize)> {
    let attributes = attributes.settled();
    let before = Attributes::of(&record_type);

    if before == attributes {
        return Ok((record_type, 0));
    }

    let becomes_admin_only = !before.admin_only && attributes.admin_only;
    let previous_prefix = before.slug_prefix.clone();
    update!(record_type {
        slug_prefix: attributes.slug_prefix.as_str(),
        icon: attributes.icon.as_str(),
        name: attributes.name.as_str(),
        fields: Some(attributes.fields.clone()),
        breadcrumbs: attributes.breadcrumbs,
        has_detail_page: attributes.has_detail_page,
        has_index_page: attributes.has_index_page,
        sellable: attributes.sellable,
        bookable: attributes.bookable,
        admin_only: attributes.admin_only,
        position: attributes.position,
    })
    .await?;
    let updated = record_type;
    let mut redirects_added = 0;

    if updated.slug_prefix != previous_prefix {
        let records = Record::query()
            .filter(Record::record_type_id.eq(updated.id))
            .select_column(Record::id);
        update!(Slug::query().filter(
            Slug::sluggable_type.eq(MorphType::of::<Record>()) & Slug::sluggable_id.is_in(records)
        ) {
            base_path: updated.slug_prefix.as_str(),
        })
        .await?;
        redirects_added = redirects::redirect_moved_prefix(&updated, &previous_prefix).await?;
    }

    let only_position_moved = Attributes {
        position: attributes.position,
        ..before
    } == attributes;

    if !only_position_moved {
        record(ActivityEvent::RecordTypeUpdated, &updated).await;
    }

    if becomes_admin_only {
        for record in Record::query()
            .filter(Record::record_type_id.eq(updated.id))
            .get()
            .await?
        {
            make_documents_private(&record).await?;
        }
    }

    Ok((updated, redirects_added))
}

pub async fn linked_from_other_types(record_type: &RecordType) -> laravel::Result<Vec<String>> {
    Ok(RecordType::relationships_to(&record_type.key)
        .await?
        .into_iter()
        .filter(|(other, _)| other.id != record_type.id)
        .map(|(other, field)| format!("{} → {}", other.name, other.field_label(&field)))
        .collect())
}

pub async fn record_count(record_type: &RecordType) -> laravel::Result<u64> {
    Record::query()
        .filter(Record::record_type_id.eq(record_type.id))
        .count()
        .await
}

pub async fn delete(record_type: RecordType) -> laravel::Result<bool> {
    if record_count(&record_type).await? > 0
        || deleted_records::count(&record_type).await? > 0
        || !linked_from_other_types(&record_type).await?.is_empty()
    {
        return Ok(false);
    }

    let prefix = format!("records.{}.", record_type.key);

    db::transaction(async |_| {
        Translation::query()
            .filter(
                Translation::translatable_type.eq(MorphType::<Translatable>::of::<RecordType>())
                    & Translation::translatable_id.eq(record_type.id),
            )
            .delete()
            .await?;
        record_type.clone().delete().await?;

        for role in Role::query().get().await? {
            let kept: Vec<String> = role
                .abilities
                .0
                .iter()
                .filter(|ability| !ability.starts_with(&prefix))
                .cloned()
                .collect();

            if kept.len() != role.abilities.0.len() {
                let mut role = role;
                update!(role { abilities: Json(kept) }).await?;
            }
        }

        Ok(())
    })
    .await?;

    record(ActivityEvent::RecordTypeDeleted, &record_type).await;

    Ok(true)
}

async fn record(event: ActivityEvent, record_type: &RecordType) {
    entry(event)
        .subject("record_type", record_type.id, &record_type.name)
        .record()
        .await;
}
