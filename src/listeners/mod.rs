mod clear_page_cache;

use laravel::event::{Event, listener};

use crate::events::ExampleEvent;

pub use clear_page_cache::*;

#[listener]
pub async fn handle_example(event: Event<ExampleEvent>) {
    tracing::info!(id = event.id, "Example event received");
}
