use laravel::event::{Event, listener};
use laravel::schedule::events::ScheduledTaskStarting;

use crate::services::system_health;

#[listener]
pub async fn record_scheduler_heartbeat(_event: Event<ScheduledTaskStarting>) -> laravel::Result<()> {
    system_health::record_heartbeat().await
}
