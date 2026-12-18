use std::path::Path;

use app::console::stagger_minute;
use laravel::db::{self, values};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};

async fn failed_job(id: &str, failed_at: Timestamp) {
    db::table("failed_jobs")
        .insert(values! {
            job_id: id.to_owned(),
            connection: "database".to_owned(),
            queue: "default".to_owned(),
            payload: "{}".to_owned(),
            error: "boom".to_owned(),
            failed_at: failed_at,
        })
        .await
        .unwrap();
}

async fn failed_job_ids() -> Vec<String> {
    db::table("failed_jobs")
        .select(["job_id"])
        .get::<(String,)>()
        .await
        .unwrap()
        .into_iter()
        .map(|(id,)| id)
        .collect()
}

#[test]
fn each_install_gets_the_same_nightly_minute_as_the_php_app() {
    assert_eq!(stagger_minute(Path::new("/home/forge/site")), 8);
    assert_eq!(
        stagger_minute(Path::new("/Users/razvaniacob/Documents/Work/Websites/wire-up")),
        37
    );
    assert_eq!(stagger_minute(Path::new("/var/www/trifecta")), 55);
}

#[test]
fn a_relative_base_path_gets_the_minute_of_the_folder_it_points_to() {
    let folder = std::env::current_dir().unwrap();

    assert_eq!(stagger_minute(Path::new(".")), stagger_minute(&folder));
}

#[laravel::test]
async fn the_nightly_run_prunes_failed_jobs_older_than_thirty_days(app: Application) {
    let minute = stagger_minute(&laravel::config().app.base_path);
    let nightly: Timestamp = format!("2030-06-15T00:{minute:02}:00Z").parse().unwrap();
    app.travel_to(nightly - 1.minutes());
    failed_job("old", nightly - (31 * 24).hours()).await;
    failed_job("recent", nightly - (29 * 24).hours()).await;

    app.command("schedule:run").await.assert_successful();
    assert_eq!(failed_job_ids().await.len(), 2);

    app.travel(1.minutes());
    app.command("schedule:run").await.assert_successful();
    assert_eq!(failed_job_ids().await, ["recent"]);
}

fn database_queue_app() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .create()
}

async fn system_jobs() -> u64 {
    db::table("jobs")
        .filter(db::col("queue").eq("system"))
        .count()
        .await
        .unwrap()
}

#[laravel::test(app = database_queue_app)]
async fn the_scheduler_works_off_system_jobs_from_the_database_queue(app: Application) {
    app.command("schedule:run").await.assert_successful();

    app::jobs::RunBackup { user_id: None }.dispatch().await.unwrap();
    assert_eq!(system_jobs().await, 1);

    app.command("schedule:run").await.assert_successful();
    assert_eq!(system_jobs().await, 0);
}
