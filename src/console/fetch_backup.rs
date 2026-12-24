use laravel::console::{Console, command};

use crate::services::backups;
use crate::services::offsite_backups::{self, Connection};
use crate::services::site_settings::SiteSettings;

/// Download a backup from off-site storage into the backups folder
#[command("wireup:backup:fetch")]
async fn fetch_backup(
    /// The backup to download; the newest one when left out
    file: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let connection = Connection::saved(&SiteSettings::current().await?);

    if !connection.connected() {
        let message =
            "Off-site backups are not connected. Turn on off-site copies in Settings → System → Backups first.";
        console.error(message);

        return Err(laravel::Error::msg(message));
    }

    let file = file
        .as_deref()
        .map(|file| file.rsplit('/').next().unwrap_or(file).trim())
        .filter(|file| !file.is_empty());

    match offsite_backups::fetch(&connection, file).await {
        Ok(fetched) => {
            console.success(format!("Downloaded {fetched} to {}.", backups::directory().display()));
            console.line(format!("  To restore it, run: wireup wireup:backup:restore {fetched}"));

            Ok(())
        }
        Err(reason) => {
            console.error(&reason);

            Err(laravel::Error::msg(reason))
        }
    }
}
