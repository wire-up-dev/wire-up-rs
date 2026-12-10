use laravel::queue::{Queueable, job};

use crate::services::{page_cache, share_images};

#[derive(Queueable)]
pub struct GenerateShareImage {
    pub kind: String,
    pub id: i64,
}

#[job(tries = 1, timeout = 120.seconds())]
impl GenerateShareImage {
    async fn handle(self) -> laravel::Result<()> {
        share_images::generate_all(&self.kind, self.id).await?;

        page_cache::flush().await
    }
}
