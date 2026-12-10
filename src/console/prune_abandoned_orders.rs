use laravel::console::{Console, command};

use crate::services::orders;

/// Delete week-old checkouts that were never paid
#[command("wireup:prune-abandoned-orders")]
async fn prune_abandoned_orders(console: &mut Console) -> laravel::Result<()> {
    let deleted = orders::prune_abandoned().await?;

    console.line(format!("Deleted {deleted} abandoned checkouts."));

    Ok(())
}
