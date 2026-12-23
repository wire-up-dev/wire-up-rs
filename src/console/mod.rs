mod check_for_updates;
pub mod create_admin;
mod create_backup;
mod export_site;
mod fetch_backup;
mod fetch_site_fonts;
mod generate_share_images;
mod import_media;
mod import_site;
pub mod install;
mod prune_abandoned_orders;
mod prune_image_cache;
mod reconcile_orders;
mod restore_backup;
mod restore_database;
mod send_booking_reminders;
mod update;

use std::path::Path;

use laravel::config::Config;
use laravel::db::{self, col};
use laravel::schedule::{self, Schedule};
use laravel::time::ToSpan;

use crate::models::Booking;
use crate::services::{activity_log, deleted_records, error_reports, redirects, visitor_stats};

const FAILED_JOB_DAYS: i64 = 30;

pub fn stagger_minute(base_path: &Path) -> u32 {
    let base_path = std::fs::canonicalize(base_path).unwrap_or_else(|_| base_path.to_path_buf());

    crc32(base_path.to_string_lossy().as_bytes()) % 60
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            }
        })
    })
}

async fn system_jobs_waiting() -> laravel::Result<bool> {
    match laravel::config().queue.default.as_str() {
        "sync" => return Ok(false),
        "database" => {}
        _ => return Ok(true),
    }

    db::table("jobs").filter(col("queue").eq("system")).exists().await
}

async fn prune_failed_jobs() -> laravel::Result<()> {
    let cutoff = laravel::now().timestamp() - (FAILED_JOB_DAYS * 24).hours();
    db::table("failed_jobs")
        .filter(col("failed_at").lt(cutoff))
        .delete()
        .await?;

    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let minute = stagger_minute(&config.app.base_path);
    let nightly = format!("00:{minute:02}");

    schedule
        .command("queue:work --queue=system --stop-when-empty")
        .every_minute()
        .when(system_jobs_waiting)
        .without_overlapping_for(70.minutes());
    schedule
        .command("wireup:send-booking-reminders")
        .every_five_minutes()
        .without_overlapping_for(10.minutes());
    schedule
        .command("wireup:reconcile-orders")
        .every_five_minutes()
        .without_overlapping_for(10.minutes());
    schedule
        .command("wireup:prune-image-cache")
        .daily_at(&nightly)
        .without_overlapping_for(120.minutes());
    schedule
        .command("wireup:prune-abandoned-orders")
        .daily_at(&nightly)
        .without_overlapping_for(120.minutes());
    schedule
        .call(|| async { redirects::prune_not_found().await.map(|_| ()) })
        .daily_at(&nightly);
    schedule
        .call(|| async { activity_log::prune().await.map(|_| ()) })
        .daily_at(&nightly);
    schedule
        .call(|| async { error_reports::prune().await.map(|_| ()) })
        .daily_at(&nightly);
    schedule
        .call(|| async { Booking::prune().await.map(|_| ()) })
        .daily_at(&nightly);
    schedule
        .call(|| async { visitor_stats::prune().await.map(|_| ()) })
        .daily_at(&nightly);
    schedule
        .call(|| async { deleted_records::prune().await.map(|_| ()) })
        .daily_at(&nightly);
    schedule.call(prune_failed_jobs).daily_at(&nightly);
    schedule.command("cache:prune").daily_at(&nightly);
    schedule
        .command("wireup:fonts:fetch")
        .daily_at(&nightly)
        .without_overlapping_for(10.minutes());
    schedule
        .command("wireup:check")
        .daily_at(&nightly)
        .without_overlapping_for(10.minutes());
    schedule
        .command("wireup:backup:create --scheduled")
        .daily_at(format!("03:{minute:02}"))
        .without_overlapping_for(120.minutes());
}

pub async fn run_self(args: &[&str]) -> Result<(), String> {
    let binary = std::env::current_exe().map_err(|error| error.to_string())?;
    let command =
        std::iter::once(binary.to_string_lossy().into_owned()).chain(args.iter().map(|arg| (*arg).to_owned()));
    let output = laravel::process::Process::new(command)
        .path(&laravel::config().app.base_path)
        .forever()
        .run()
        .await
        .map_err(|error| error.to_string())?;

    if output.successful() {
        Ok(())
    } else {
        Err(format!("{}\n{}", output.output(), output.error_output())
            .trim()
            .to_owned())
    }
}
