use laravel::queue::{Queueable, job};

use crate::services::{updater, updates};

#[derive(Queueable)]
pub struct RunSystemUpdate {
    pub tag: String,
}

#[job(queue = "system", tries = 1, timeout = 180.minutes())]
impl RunSystemUpdate {
    async fn handle(self) -> laravel::Result<()> {
        if updates::state().await.status != "pending" {
            return Ok(());
        }

        updater::run(&self.tag).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        updates::write_state("failed", &self.tag, None, Some(&error.to_string()), false, None).await
    }
}
