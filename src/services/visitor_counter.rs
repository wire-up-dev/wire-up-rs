use std::collections::BTreeSet;

use laravel::db::{self, col};
use laravel::prelude::*;

const AUTOMATED_AGENTS: [&str; 31] = [
    "bot",
    "crawler",
    "spider",
    "slurp",
    "headless",
    "monitor",
    "uptime",
    "preview",
    "fetcher",
    "scraper",
    "archiver",
    "validator",
    "lighthouse",
    "curl",
    "wget",
    "httpie",
    "python",
    "java/",
    "go-http-client",
    "okhttp",
    "axios",
    "guzzle",
    "libwww",
    "phantomjs",
    "puppeteer",
    "playwright",
    "facebookexternalhit",
    "embedly",
    "whatsapp",
    "telegram",
    "reqwest",
];

pub fn looks_automated(user_agent: Option<&str>) -> bool {
    let agent = user_agent.unwrap_or_default().trim().to_lowercase();

    agent.is_empty() || AUTOMATED_AGENTS.iter().any(|needle| agent.contains(needle))
}

pub async fn online_now(minutes: i64) -> laravel::Result<usize> {
    if laravel::config().session.driver != laravel::config::session::Driver::Database {
        return Ok(0);
    }

    let since = laravel::now().timestamp() - minutes.minutes();
    let rows: Vec<(Option<String>, Option<String>)> = db::table("sessions")
        .select((col("ip_address"), col("user_agent")))
        .filter(col("user_id").is_null() & col("last_activity").gt(since))
        .get()
        .await?;

    Ok(rows
        .into_iter()
        .filter(|(_, agent)| !looks_automated(agent.as_deref()))
        .collect::<BTreeSet<_>>()
        .len())
}
