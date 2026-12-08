mod export_site;
mod import_site;
mod inspire;

use laravel::schedule::{self, Schedule};

use crate::services::redirects;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .call(|| async { redirects::prune_not_found().await.map(|_| ()) })
        .daily();
}
