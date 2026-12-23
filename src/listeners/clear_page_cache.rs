use laravel::event::{Event, listener};
use laravel::model::{Created, Deleted, Updated};

use crate::models::{Category, Media, Page, Record, RecordType};
use crate::services::page_cache;

#[listener]
pub async fn page_created(_: Event<Created<Page>>) -> laravel::Result<()> {
    page_cache::flush().await
}

#[listener]
pub async fn page_updated(_: Event<Updated<Page>>) -> laravel::Result<()> {
    page_cache::flush().await
}

#[listener]
pub async fn page_deleted(_: Event<Deleted<Page>>) -> laravel::Result<()> {
    page_cache::flush().await
}

#[listener]
pub async fn record_created(_: Event<Created<Record>>) -> laravel::Result<()> {
    page_cache::flush().await
}

#[listener]
pub async fn record_updated(_: Event<Updated<Record>>) -> laravel::Result<()> {
    page_cache::flush().await
}

#[listener]
pub async fn record_deleted(_: Event<Deleted<Record>>) -> laravel::Result<()> {
    page_cache::flush().await
}

#[listener]
pub async fn media_updated(_: Event<Updated<Media>>) -> laravel::Result<()> {
    page_cache::flush().await
}

#[listener]
pub async fn category_created(_: Event<Created<Category>>) -> laravel::Result<()> {
    page_cache::flush().await
}

#[listener]
pub async fn category_updated(_: Event<Updated<Category>>) -> laravel::Result<()> {
    page_cache::flush().await
}

#[listener]
pub async fn category_deleted(_: Event<Deleted<Category>>) -> laravel::Result<()> {
    page_cache::flush().await
}

#[listener]
pub async fn record_type_created(_: Event<Created<RecordType>>) -> laravel::Result<()> {
    page_cache::flush().await
}

#[listener]
pub async fn record_type_updated(_: Event<Updated<RecordType>>) -> laravel::Result<()> {
    page_cache::flush().await
}

#[listener]
pub async fn record_type_deleted(_: Event<Deleted<RecordType>>) -> laravel::Result<()> {
    page_cache::flush().await
}
