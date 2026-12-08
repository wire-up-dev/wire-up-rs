use laravel::event::{Event, listener};
use laravel::model::{Created, Deleted, Updated};

use crate::localization;
use crate::models::Locale;

#[listener(at_dispatch)]
pub async fn flush_locales_on_create(_event: Event<Created<Locale>>) {
    localization::flush_locales().await;
}

#[listener(at_dispatch)]
pub async fn flush_locales_on_update(_event: Event<Updated<Locale>>) {
    localization::flush_locales().await;
}

#[listener(at_dispatch)]
pub async fn flush_locales_on_delete(_event: Event<Deleted<Locale>>) {
    localization::flush_locales().await;
}
