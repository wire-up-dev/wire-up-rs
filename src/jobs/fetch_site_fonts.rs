use laravel::queue::{Queueable, job};

use crate::services::site_fonts;

#[derive(Queueable)]
pub struct FetchSiteFonts {}

#[job(tries = 1, timeout = 300.seconds())]
impl FetchSiteFonts {
    async fn handle(self) -> laravel::Result<()> {
        site_fonts::fetch_missing().await.map(|_| ())
    }
}
