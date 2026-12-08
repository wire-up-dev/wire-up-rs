use laravel::event::{Event, listener};
use laravel::model::{Created, Deleted, Updated};

use crate::models::Redirect;
use crate::services::redirects;

#[listener]
pub async fn redirect_created(_: Event<Created<Redirect>>) {
    redirects::forget().await;
}

#[listener]
pub async fn redirect_updated(_: Event<Updated<Redirect>>) {
    redirects::forget().await;
}

#[listener]
pub async fn redirect_deleted(_: Event<Deleted<Redirect>>) {
    redirects::forget().await;
}
