mod clear_page_cache;
mod flush_locales;
mod flush_redirects;
mod scheduler_heartbeat;
mod share_images;

use laravel::event::{Event, listener};

use crate::events::ExampleEvent;

pub use clear_page_cache::*;
pub use flush_locales::*;
pub use flush_redirects::*;
pub use scheduler_heartbeat::*;
pub use share_images::*;

#[listener]
pub async fn handle_example(event: Event<ExampleEvent>) {
    tracing::info!(id = event.id, "Example event received");
}
