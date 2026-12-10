mod export_site;
mod generate_share_images;
mod import_media;
mod import_site;
mod inspire;
mod prune_abandoned_orders;
mod prune_image_cache;
mod reconcile_orders;
mod send_booking_reminders;

use laravel::schedule::{self, Schedule};

use crate::models::Booking;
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
    schedule
        .command("wireup:send-booking-reminders")
        .every_five_minutes()
        .without_overlapping();
    schedule.call(|| async { Booking::prune().await.map(|_| ()) }).daily();
    schedule
        .command("wireup:reconcile-orders")
        .every_five_minutes()
        .without_overlapping();
    schedule
        .command("wireup:prune-abandoned-orders")
        .daily()
        .without_overlapping();
}
