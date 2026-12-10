use laravel::console::{Console, command};
use laravel::time::ToSpan;
use serde_json::json;

use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::backups;
use crate::services::offsite_backups::{self, Connection};
use crate::services::site_settings::SiteSettings;

/// Back up the database and uploaded files to the backups folder
#[command("wireup:backup:create")]
async fn create_backup(
    /// Run as the automatic backup, only when automatic backups are switched on
    #[arg(long)]
    scheduled: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let settings = SiteSettings::current().await?;

    if scheduled && !backups::enabled(&settings) {
        return Ok(());
    }

    if scheduled && backups::frequency(&settings) == "weekly" {
        let now = laravel::now().timestamp();
        let six_days_ago = now.checked_sub(144.hours()).unwrap_or(now);

        if backups::last_automatic().is_some_and(|last| last > six_days_ago) {
            return Ok(());
        }
    }

    match backups::create(scheduled).await {
        Ok(archive) => {
            let file = archive
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();

            entry(ActivityEvent::BackupCreated).label(&file).record().await;
            console.info(format!("Backed up to {}", archive.display()));

            let connection = Connection::saved(&settings);

            if !connection.connected() {
                return Ok(());
            }

            match offsite_backups::copy_new_backup(&settings, &archive).await {
                None => console.info(format!("Copied off-site to {}", connection.location())),
                Some(reason) => {
                    console.warn(format!("The off-site copy failed: {reason}"));

                    if scheduled {
                        backups::notify_failure(&settings, &reason, true).await;
                    }
                }
            }

            Ok(())
        }
        Err(error) => {
            let reason = error.to_string();

            entry(ActivityEvent::BackupFailed)
                .properties(json!({ "reason": reason }))
                .record()
                .await;

            if scheduled {
                backups::notify_failure(&settings, &reason, false).await;
            }

            Err(error)
        }
    }
}
