use laravel::queue::{Queueable, job};
use serde_json::json;

use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::site_settings::SiteSettings;
use crate::services::{backups, offsite_backups};

#[derive(Queueable)]
pub struct RunBackup {
    pub user_id: Option<i64>,
}

#[job(queue = "system", tries = 1, timeout = 60.minutes(), unique_for = 70.minutes())]
impl RunBackup {
    async fn handle(self) -> laravel::Result<()> {
        if backups::state().await.status != "pending" {
            return Ok(());
        }

        backups::mark_running().await?;

        let archive = backups::create(false).await?;
        let file = archive
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();

        entry(ActivityEvent::BackupCreated)
            .label(&file)
            .by(self.user_id)
            .record()
            .await;
        offsite_backups::copy_new_backup(&SiteSettings::current().await?, &archive).await;
        backups::mark_finished(&file).await?;

        Ok(())
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        backups::mark_failed(&error.to_string()).await?;
        entry(ActivityEvent::BackupFailed)
            .properties(json!({ "reason": error.to_string() }))
            .by(self.user_id)
            .record()
            .await;

        Ok(())
    }
}
