use std::path::Path;

use laravel::queue::{Queueable, job};

use crate::models::{Role, User};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::site_importer::{self, Report};
use crate::services::transfers;

#[derive(Queueable)]
pub struct RunSiteImport {
    pub path: String,
    pub owner_id: Option<i64>,
    pub delete_bundle: bool,
}

#[job(queue = "system", tries = 1, timeout = 60.minutes(), unique_for = 70.minutes())]
impl RunSiteImport {
    async fn handle(self) -> laravel::Result<()> {
        let bundle = self.bundle();

        if transfers::state().await.status != "pending" {
            return Ok(());
        }

        transfers::mark_running(&bundle, "Reading the bundle").await?;

        let report = site_importer::inspect(Path::new(&self.path), false).await?;

        if !report.problems.is_empty() {
            transfers::mark_failed(&bundle, &report.problems.join("\n")).await?;
            self.clean_up();

            return Ok(());
        }

        transfers::mark_running(&bundle, "Replacing site content").await?;

        let keep_private_settings = !owner_bypasses(self.owner_id).await?;
        let report = site_importer::import(Path::new(&self.path), self.owner_id, keep_private_settings).await?;

        transfers::mark_finished(&bundle, &summary(&report)).await?;
        entry(ActivityEvent::SiteImported)
            .label(&bundle)
            .by(if report.accounts { None } else { self.owner_id })
            .record()
            .await;
        self.clean_up();

        Ok(())
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        transfers::mark_failed(&self.bundle(), &error.to_string()).await?;
        self.clean_up();

        Ok(())
    }
}

impl RunSiteImport {
    fn bundle(&self) -> String {
        Path::new(&self.path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn clean_up(&self) {
        if self.delete_bundle && Path::new(&self.path).is_file() {
            std::fs::remove_file(&self.path).ok();
        }
    }
}

async fn owner_bypasses(owner_id: Option<i64>) -> laravel::Result<bool> {
    let Some(owner_id) = owner_id else {
        return Ok(false);
    };

    let Some(role_id) = User::find(owner_id).await?.and_then(|user| user.role_id) else {
        return Ok(false);
    };

    Ok(Role::find(role_id).await?.is_some_and(|role| role.bypass))
}

pub fn summary(report: &Report) -> String {
    report
        .tables
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(table, count)| format!("{count} {table}"))
        .chain([format!("{} media files", report.media.present)])
        .collect::<Vec<_>>()
        .join(", ")
}
