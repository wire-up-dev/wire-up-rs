use laravel::db;
use laravel::event::{Event, listener};
use laravel::model::{Created, Deleted, Updated};

use crate::jobs::GenerateShareImage;
use crate::models::behaviours::HasPublishing;
use crate::models::{Page, Record};
use crate::services::share_images;

async fn queue(kind: &'static str, id: i64, locales: Vec<String>) -> laravel::Result<()> {
    if locales.is_empty() || !share_images::enabled() {
        return Ok(());
    }

    db::after_commit(move || async move {
        GenerateShareImage {
            kind: kind.to_owned(),
            id,
        }
        .dispatch()
        .await?;

        Ok(())
    })
    .await
}

#[listener]
pub async fn page_share_image_created(event: Event<Created<Page>>) -> laravel::Result<()> {
    queue("page", event.model.id, event.model.published_locales()).await
}

#[listener]
pub async fn page_share_image_updated(event: Event<Updated<Page>>) -> laravel::Result<()> {
    queue("page", event.model.id, event.model.published_locales()).await
}

#[listener]
pub async fn page_share_image_deleted(event: Event<Deleted<Page>>) {
    share_images::forget("page", event.model.id);
}

#[listener]
pub async fn record_share_image_created(event: Event<Created<Record>>) -> laravel::Result<()> {
    queue("record", event.model.id, event.model.published_locales()).await
}

#[listener]
pub async fn record_share_image_updated(event: Event<Updated<Record>>) -> laravel::Result<()> {
    queue("record", event.model.id, event.model.published_locales()).await
}

#[listener]
pub async fn record_share_image_deleted(event: Event<Deleted<Record>>) {
    share_images::forget("record", event.model.id);
}
