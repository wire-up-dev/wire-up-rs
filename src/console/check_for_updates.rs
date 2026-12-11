use laravel::console::{Console, command};

use crate::services::site_settings::SiteSettings;
use crate::services::updates;

/// Check GitHub for a newer Wire Up release
#[command("wireup:check")]
async fn check_for_updates(console: &mut Console) -> laravel::Result<()> {
    let latest = updates::check().await;
    let current = updates::current_version();

    console.line(format!("Current version  {current}"));
    console.line(format!(
        "Latest version   {}",
        latest.version.as_deref().unwrap_or("unknown")
    ));

    if latest.failed {
        console.warn("Couldn’t reach the release server.");
    } else if latest.version.is_none() {
        console.warn("No release tags found.");
    } else if let Some(available) = updates::available().await {
        console.info(format!("Update available: {available}."));
    } else {
        console.info("Up to date.");
    }

    if let Some(held_back) = &latest.held_back {
        console.line(format!(
            "{held_back} is out and will be offered once its files are ready."
        ));
    }

    let auto_update = SiteSettings::current().await?.flag("auto_update", false);

    if auto_update
        && let Some(available) = updates::available().await
        && updates::may_start().await
    {
        updates::queue_update(&available).await?;
        console.info(format!("Auto-update to {available} queued."));
    }

    Ok(())
}
