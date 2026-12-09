use laravel::db;
use laravel::model::{create, update};
use laravel::time::Timestamp;

use crate::localization;
use crate::models::behaviours::{
    HasPublishing, HasRevisions, HasSlugs, HasTranslations, PublishingStatus, TranslatedTexts,
};
use crate::models::{Block, ContentStatus, Mediable, Page};
use crate::services::activity_log::{ActivityEvent, entry};
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Created,
    Updated,
    Published,
    Scheduled,
    Unpublished,
    Duplicated,
    Deleted,
}

pub trait ManagedContent: HasRevisions + HasPublishing {
    const SUBJECT: &'static str;

    fn event(change: Change) -> ActivityEvent;

    fn save_publication(
        &mut self,
        status: ContentStatus,
        published_at: Option<Timestamp>,
    ) -> impl Future<Output = laravel::Result<()>> + Send;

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
        }
    }

    async fn save_publication(
        &mut self,
        status: ContentStatus,
        published_at: Option<Timestamp>,
    ) -> laravel::Result<()> {
        let page = self;
        update!(page {
            status,
            published_at,
            updated_at: laravel::now(),
        })
        .await?;

        Ok(())
    }

    async fn remove(self) -> laravel::Result<()> {
        self.delete().await
    }
}

pub async fn log<C: ManagedContent>(content: &C, change: Change) -> laravel::Result<()> {
    let title = content.translation("title").await?;
    entry(C::event(change))
        .subject(C::SUBJECT, content.key(), &title)
        .record()
        .await;

    Ok(())
}

pub async fn content_saved<C: ManagedContent>(
    content: &C,
    before: PublishingStatus,
    revised: bool,
) -> laravel::Result<()> {
    let after = content.computed_status();
    let change = if after == before {
        revised.then_some(Change::Updated)
    } else {
        Some(match after {
            PublishingStatus::Published => Change::Published,
            PublishingStatus::Scheduled => Change::Scheduled,
            _ if matches!(before, PublishingStatus::Published | PublishingStatus::Scheduled) => Change::Unpublished,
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
        content.save_publication(status, published_at).await?;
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
            .save_publication(content.status(), content.published_at())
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

pub async fn copy_titles<C: ManagedContent>(content: &C, title: Option<&str>) -> laravel::Result<TranslatedTexts> {
    let mut titles = content.translations_for("title").await?;
    for body in titles.values_mut() {
        if !body.is_empty() {
            *body = format!("Copy of {body}");
        }
    }
    if let Some(title) = title {
        titles.insert(localization::current_locale(), title.to_owned());
    }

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
        page.store_translations(&TranslatedTexts::from([(
            "title".to_owned(),
            [(localization::current_locale(), title.to_owned())].into(),
        )]))
        .await?;
        page.set_slugs().await?;
        log(&page, Change::Created).await?;

        Ok(page)
    })
    .await
}

pub async fn duplicate_page(source: &Page, title: Option<&str>) -> laravel::Result<Page> {
    db::transaction(async |_| {
        let copy = create!(Page {
            status: ContentStatus::Draft,
            metadata: source.metadata.clone(),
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
    };

    json!({ "value": value, "label": localization::t(label).await, "color": color })
}
