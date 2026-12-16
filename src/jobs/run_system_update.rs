use laravel::queue::{Queueable, job};

use crate::services::{updater, updates};

#[derive(Queueable)]
pub struct RunSystemUpdate {
    pub tag: String,
}

#[job(queue = "system", tries = 1, timeout = 180.minutes(), unique_for = 190.minutes())]
impl RunSystemUpdate {
    fn unique_id(&self) -> String {
        self.tag.clone()
    }

    async fn handle(self) -> laravel::Result<()> {
        let state = updates::state().await;
        if state.status != "pending" || state.tag.as_deref() != Some(self.tag.as_str()) {
            return Ok(());
        }

        updater::run(&self.tag).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        updater::record_job_failure(&self.tag, &error.to_string()).await;

        Ok(())
    }
}
