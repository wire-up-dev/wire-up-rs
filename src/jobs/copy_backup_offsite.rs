use laravel::queue::{Queueable, job};

use crate::localization::t;
use crate::services::backups;
use crate::services::offsite_backups::{self, Connection};
use crate::services::site_settings::SiteSettings;

#[derive(Queueable)]
pub struct CopyBackupOffsite {
    pub file: String,
}

#[job(queue = "system", tries = 1, timeout = 60.minutes(), unique_for = 70.minutes())]
impl CopyBackupOffsite {
    async fn handle(self) -> laravel::Result<()> {
        let settings = SiteSettings::current().await?;

        let Some(archive) = backups::find(&self.file) else {
            offsite_backups::mark_failed(&self.file, &t("That backup is no longer on this server.").await).await?;

            return Ok(());
        };

        if !Connection::saved(&settings).connected() {
            offsite_backups::mark_failed(&self.file, &t("Off-site storage is not connected.").await).await?;

            return Ok(());
        }

        offsite_backups::copy_new_backup(&settings, &archive).await;

        Ok(())
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        offsite_backups::mark_failed(&self.file, &offsite_backups::reason(error)).await
    }
}
