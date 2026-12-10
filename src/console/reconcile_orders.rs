use laravel::console::{Console, command};

use crate::services::orders;

/// Settle checkouts that ended without reaching the site
#[command("wireup:reconcile-orders")]
async fn reconcile_orders(console: &mut Console) -> laravel::Result<()> {
    let reconciled = orders::reconcile().await?;

    for reference in &reconciled.unreachable {
        console.warn(format!("Could not check order {reference} with Stripe."));
    }
    console.line(format!("Checked {} unfinished orders.", reconciled.checked));

    Ok(())
}
