use laravel::cache;
use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::time::Timestamp;

pub const HEARTBEAT: &str = "wireup:scheduler:heartbeat";
pub const SCHEDULER_GRACE_MINUTES: i64 = 10;
pub const WAITING_JOB_MINUTES: i64 = 15;
pub const FAILED_JOBS_DISMISSED: &str = "wireup:health:failed-jobs-dismissed";

async fn stored_time(key: &str) -> laravel::Result<Option<Timestamp>> {
    Ok(cache::get::<String>(key).await?.and_then(|value| value.parse().ok()))
}

async fn store_now(key: &str) -> laravel::Result<()> {
    cache::put(key, laravel::now().timestamp().to_string(), 3650.days()).await
}

pub fn store_problems(cache_store: &str, queue_connection: &str) -> Vec<String> {
    let mut problems = Vec::new();

    if !matches!(cache_store, "database" | "redis" | "failover") {
        problems.push(format!(
            "CACHE_STORE is \"{cache_store}\", so each process keeps its own cache and updates never start. Set CACHE_STORE=database in .env."
        ));
    }

    if !matches!(queue_connection, "database" | "redis" | "sqs" | "cloud") {
        problems.push(format!(
            "QUEUE_CONNECTION is \"{queue_connection}\", so emails, webhooks and updates skip the queue worker. Set QUEUE_CONNECTION=database in .env."
        ));
    }

    problems
}

pub fn configuration_problems() -> Vec<String> {
    let config = laravel::config();

    if !config.app.env.is_production() {
        return Vec::new();
    }

    store_problems(&config.cache.default, &config.queue.default)
}

pub async fn record_heartbeat() -> laravel::Result<()> {
    store_now(HEARTBEAT).await
}

pub async fn scheduler_last_ran() -> laravel::Result<Option<Timestamp>> {
    stored_time(HEARTBEAT).await
}

pub async fn scheduler_is_running() -> laravel::Result<bool> {
    let cutoff = laravel::now().timestamp() - SCHEDULER_GRACE_MINUTES.minutes();

    Ok(scheduler_last_ran().await?.is_some_and(|last| last > cutoff))
}

pub async fn waiting_jobs() -> laravel::Result<u64> {
    if laravel::config().queue.default != "database" {
        return Ok(0);
    }
    let cutoff = laravel::now().timestamp() - WAITING_JOB_MINUTES.minutes();

    db::table("jobs")
        .filter(col("queue").ne("system") & col("available_at").lt(cutoff))
        .count()
        .await
}

pub async fn failed_jobs_this_week() -> laravel::Result<u64> {
    let week_ago = laravel::now().timestamp() - 168.hours();
    let since = match stored_time(FAILED_JOBS_DISMISSED).await? {
        Some(dismissed) if dismissed > week_ago => dismissed,
        _ => week_ago,
    };

    db::table("failed_jobs")
        .filter(col("failed_at").gt(since))
        .count()
        .await
}

pub async fn dismiss_failed_jobs() -> laravel::Result<()> {
    store_now(FAILED_JOBS_DISMISSED).await
}
