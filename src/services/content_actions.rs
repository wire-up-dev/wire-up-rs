use laravel::db;
use laravel::model::{create, update};
use laravel::time::Timestamp;

use crate::localization;
use crate::models::behaviours::{
    HasPublishing, HasRevisions, HasSlugs, HasTranslations, PublishingStatus, TranslatedTexts, with_unpublish_at,
};
use crate::models::{Block, ContentStatus, Mediable, Page, Record, RecordType, field_key};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::deleted_records::{self, IncomingLink};
use crate::services::editor_media::make_documents_private;
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Created,
    Updated,
    Published,
    Scheduled,
    Unpublished,
    Duplicated,
    Deleted,
    DraftSaved,
    DraftDiscarded,
}

pub trait ManagedContent: HasRevisions + HasPublishing {
    const SUBJECT: &'static str;

    fn event(change: Change) -> ActivityEvent;

    fn log_properties(&self) -> impl Future<Output = laravel::Result<Value>> + Send {
        async { Ok(json!({})) }
    }

    fn save_row(
        &mut self,
        status: ContentStatus,
        published_at: Option<Timestamp>,
        metadata: Option<Value>,
    ) -> impl Future<Output = laravel::Result<()>> + Send;

    fn touch(&mut self) -> impl Future<Output = laravel::Result<()>> + Send;

    fn save_publication(
        &mut self,
        status: ContentStatus,
        published_at: Option<Timestamp>,
        unpublish_at: Option<Timestamp>,
    ) -> impl Future<Output = laravel::Result<()>> + Send {
        let metadata = with_unpublish_at(self.metadata(), unpublish_at);

        self.save_row(status, published_at, metadata)
    }

    fn save_details(
        &mut self,
        _data: Option<Map<String, Value>>,
        _stock: Option<Option<u32>>,
    ) -> impl Future<Output = laravel::Result<()>> + Send {
        async { Ok(()) }
    }

    fn after_save(&self) -> impl Future<Output = laravel::Result<()>> + Send {
        async { Ok(()) }
    }

    fn remove(self) -> impl Future<Output = laravel::Result<()>> + Send;
}

impl ManagedContent for Page {
    const SUBJECT: &'static str = "page";

    fn event(change: Change) -> ActivityEvent {
        match change {
            Change::Created => ActivityEvent::PageCreated,
            Change::Updated => ActivityEvent::PageUpdated,
            Change::Published => ActivityEvent::PagePublished,
            Change::Scheduled => ActivityEvent::PageScheduled,
            Change::Unpublished => ActivityEvent::PageUnpublished,
            Change::Duplicated => ActivityEvent::PageDuplicated,
            Change::Deleted => ActivityEvent::PageDeleted,
            Change::DraftSaved => ActivityEvent::PageDraftSaved,
            Change::DraftDiscarded => ActivityEvent::PageDraftDiscarded,
        }
    }

    async fn save_row(
        &mut self,
        status: ContentStatus,
        published_at: Option<Timestamp>,
        metadata: Option<Value>,
    ) -> laravel::Result<()> {
        let page = self;
        update!(page {
            status,
            published_at,
            metadata,
        })
        .await?;

        Ok(())
    }

    async fn touch(&mut self) -> laravel::Result<()> {
        let page = self;
        update!(page {
            updated_at: laravel::now()
        })
        .await?;

        Ok(())
    }

    async fn remove(self) -> laravel::Result<()> {
        self.delete().await
    }
}

impl ManagedContent for Record {
    const SUBJECT: &'static str = "record";

    fn event(change: Change) -> ActivityEvent {
        match change {
            Change::Created => ActivityEvent::RecordCreated,
            Change::Updated => ActivityEvent::RecordUpdated,
            Change::Published => ActivityEvent::RecordPublished,
            Change::Scheduled => ActivityEvent::RecordScheduled,
            Change::Unpublished => ActivityEvent::RecordUnpublished,
            Change::Duplicated => ActivityEvent::RecordDuplicated,
            Change::Deleted => ActivityEvent::RecordDeleted,
            Change::DraftSaved => ActivityEvent::RecordDraftSaved,
            Change::DraftDiscarded => ActivityEvent::RecordDraftDiscarded,
        }
    }

    async fn log_properties(&self) -> laravel::Result<Value> {
        let record_type = RecordType::query().find_or_fail(self.record_type_id).await?;

        Ok(json!({ "type": record_type.key }))
    }

    async fn save_row(
        &mut self,
        status: ContentStatus,
        published_at: Option<Timestamp>,
        metadata: Option<Value>,
    ) -> laravel::Result<()> {
        let record = self;
        update!(record {
            status,
            published_at,
            metadata,
        })
        .await?;

        Ok(())
    }

    async fn touch(&mut self) -> laravel::Result<()> {
        let record = self;
        update!(record {
            updated_at: laravel::now()
        })
        .await?;

        Ok(())
    }

    async fn save_details(
        &mut self,
        data: Option<Map<String, Value>>,
        stock: Option<Option<u32>>,
    ) -> laravel::Result<()> {
        let record = self;
        if let Some(data) = data {
            update!(record {
                data: Some(Value::Object(data)),
            })
            .await?;
        }
        if let Some(stock) = stock {
            update!(record { stock }).await?;
        }

        Ok(())
    }

    async fn after_save(&self) -> laravel::Result<()> {
        let record_type = RecordType::query().find_or_fail(self.record_type_id).await?;
        if record_type.admin_only {
            make_documents_private(self).await?;
        }

        Ok(())
    }

    async fn remove(self) -> laravel::Result<()> {
        let links = unlink(&self).await?;
        deleted_records::keep(&self, links).await?;
        self.delete().await
    }
}

async fn unlink(record: &Record) -> laravel::Result<Vec<IncomingLink>> {
    let mut links = Vec::new();
    let record_type = RecordType::query().find_or_fail(record.record_type_id).await?;

    for (linking_type, field) in RecordType::relationships_to(&record_type.key).await? {
        let key = field_key(&field);
        let linking = Record::query()
            .filter(Record::record_type_id.eq(linking_type.id) & Record::data.path(&key).json_contains(record.id))
            .get()
            .await?;

        for linking in linking {
            let mut data = linking
                .data
                .as_ref()
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            if let Some(Value::Array(ids)) = data.get(&key)
                && let Some(position) = ids.iter().position(|id| linked_id(id) == Some(record.id))
            {
                links.push(IncomingLink {
                    record_id: linking.id,
                    field: key.clone(),
                    position,
                });
            }
            let ids: Vec<Value> = match data.get(&key) {
                Some(Value::Array(ids)) => ids
                    .iter()
                    .filter(|id| linked_id(id) != Some(record.id))
                    .cloned()
                    .collect(),
                _ => Vec::new(),
            };
            data.insert(
                key.clone(),
                if ids.is_empty() { Value::Null } else { Value::Array(ids) },
            );

            update!(Record::query().filter(Record::id.eq(linking.id)) {
                data: Some(Value::Object(data)),
            })
            .await?;
        }
    }

    Ok(links)
}

fn linked_id(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

pub async fn log<C: ManagedContent>(content: &C, change: Change) -> laravel::Result<()> {
    let title = content.translation("title").await?;
    entry(C::event(change))
        .subject(C::SUBJECT, content.key(), &title)
        .properties(content.log_properties().await?)
        .record()
        .await;

    Ok(())
}

pub async fn content_saved<C: ManagedContent>(
    content: &mut C,
    before: PublishingStatus,
    revised: bool,
) -> laravel::Result<()> {
    if revised {
        content.touch().await?;
    }

    let after = content.computed_status();
    let change = if after == before {
        revised.then_some(Change::Updated)
    } else {
        Some(match after {
            PublishingStatus::Published => Change::Published,
            PublishingStatus::Scheduled => Change::Scheduled,
            PublishingStatus::Draft | PublishingStatus::Private if before.is_public() => Change::Unpublished,
            _ => Change::Updated,
        })
    };

    if let Some(change) = change {
        log(content, change).await?;
    }

    Ok(())
}

pub async fn set_status<C: ManagedContent>(content: &mut C, requested: PublishingStatus) -> laravel::Result<()> {
    db::transaction(async |_| {
        content.record_baseline_revision().await?;
        let before = content.computed_status();
        let (status, published_at) = content.publication_attributes(requested, content.published_at());
        let unpublish_at = content
            .unpublish_at()
            .filter(|at| status == ContentStatus::Published && *at > laravel::now().timestamp());
        content.save_publication(status, published_at, unpublish_at).await?;
        let revised = content.record_revision().await?;

        content_saved(content, before, revised).await
    })
    .await
}

pub async fn add_to_category<C: ManagedContent>(content: &mut C, category_id: i64) -> laravel::Result<bool> {
    if content.category_ids().await?.contains(&category_id) {
        return Ok(false);
    }

    db::transaction(async |_| {
        content.record_baseline_revision().await?;
        let before = content.computed_status();
        content.attach_categories(&[category_id]).await?;
        content
            .save_publication(content.status(), content.published_at(), content.unpublish_at())
            .await?;
        let revised = content.record_revision().await?;

        content_saved(content, before, revised).await
    })
    .await?;

    Ok(true)
}

pub async fn delete<C: ManagedContent>(content: C) -> laravel::Result<()> {
    db::transaction(async |_| {
        log(&content, Change::Deleted).await?;
        content.remove().await
    })
    .await
}

pub async fn copy_titles<C: ManagedContent>(content: &C, title: &str) -> laravel::Result<TranslatedTexts> {
    let mut titles = content.translations_for("title").await?;
    for body in titles.values_mut() {
        if !body.is_empty() {
            *body = format!("Copy of {body}");
        }
    }
    titles.insert(localization::current_locale(), title.to_owned());

    Ok(TranslatedTexts::from([
        ("title".to_owned(), titles),
        ("description".to_owned(), content.translations_for("description").await?),
    ]))
}

pub async fn copy_owned<C: ManagedContent>(source: &C, copy: &C) -> laravel::Result<()> {
    for block in source.block_rows().await? {
        create!(Block {
            blockable_type: C::blockable(),
            blockable_id: copy.key(),
            r#type: block.r#type,
            position: block.position,
            content: block.content.or_else(|| Some(serde_json::json!({}))),
        })
        .await?;
    }

    for item in Mediable::query().filter(source.mediable_owner()).get().await? {
        create!(Mediable {
            media_id: item.media_id,
            mediable_type: C::media_owner(),
            mediable_id: copy.key(),
            role: item.role,
            locale: item.locale,
            position: item.position,
            crop: item.crop,
            metadata: item.metadata,
        })
        .await?;
    }

    copy.attach_categories(&source.category_ids().await?).await
}

pub async fn create_page(title: &str) -> laravel::Result<Page> {
    db::transaction(async |_| {
        let page = create!(Page {
            status: ContentStatus::Draft,
            metadata: json!({ "published_locales": [localization::default_locale()] }),
        })
        .await?;
        page.store_translations(&titled(title)).await?;
        page.set_slugs().await?;
        log(&page, Change::Created).await?;

        Ok(page)
    })
    .await
}

pub async fn duplicate_page(source: &Page, title: &str) -> laravel::Result<Page> {
    db::transaction(async |_| {
        let copy = create!(Page {
            status: ContentStatus::Draft,
            metadata: with_unpublish_at(source.metadata.as_ref(), None),
        })
        .await?;
        copy.store_translations(&copy_titles(source, title).await?).await?;
        copy_owned(source, &copy).await?;
        copy.set_slugs().await?;
        log(&copy, Change::Duplicated).await?;

        Ok(copy)
    })
    .await
}

fn titled(title: &str) -> TranslatedTexts {
    TranslatedTexts::from([(
        "title".to_owned(),
        [(localization::current_locale(), title.to_owned())].into(),
    )])
}

pub async fn create_record(record_type: &RecordType, title: &str) -> laravel::Result<Record> {
    db::transaction(async |_| {
        let record = create!(Record {
            record_type_id: record_type.id,
            status: ContentStatus::Draft,
            metadata: json!({ "published_locales": [localization::default_locale()] }),
        })
        .await?;
        record.store_translations(&titled(title)).await?;
        record.set_slugs().await?;
        log(&record, Change::Created).await?;

        Ok(record)
    })
    .await
}

pub async fn duplicate_record(source: &Record, title: &str) -> laravel::Result<Record> {
    db::transaction(async |_| {
        let copy = create!(Record {
            record_type_id: source.record_type_id,
            status: ContentStatus::Draft,
            data: source.data.clone(),
            metadata: with_unpublish_at(source.metadata.as_ref(), None),
        })
        .await?;
        copy.store_translations(&copy_titles(source, title).await?).await?;
        copy_owned(source, &copy).await?;
        copy.set_slugs().await?;
        log(&copy, Change::Duplicated).await?;

        Ok(copy)
    })
    .await
}

pub async fn status_json(status: PublishingStatus) -> serde_json::Value {
    let (value, label, color) = match status {
        PublishingStatus::Draft => ("draft", "Draft", "zinc"),
        PublishingStatus::Published => ("published", "Published", "green"),
        PublishingStatus::Private => ("private", "Private", "red"),
        PublishingStatus::Scheduled => ("scheduled", "Scheduled", "orange"),
        PublishingStatus::Ended => ("ended", "Ended", "zinc"),
    };

    json!({ "value": value, "label": localization::t(label).await, "color": color })
}
