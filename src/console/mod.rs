mod export_site;
mod generate_share_images;
mod import_media;
mod import_site;
mod inspire;
mod prune_image_cache;

use laravel::schedule::{self, Schedule};

use crate::services::{activity_log, error_reports, redirects};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .call(|| async { redirects::prune_not_found().await.map(|_| ()) })
        .daily();
    schedule
        .call(|| async { activity_log::prune().await.map(|_| ()) })
        .daily();
    schedule
        .call(|| async { error_reports::prune().await.map(|_| ()) })
        .daily();
    schedule
        .command("wireup:prune-image-cache")
        .daily()
        .without_overlapping();
}
