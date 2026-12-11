use laravel::cache;
use laravel::http::client;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::services::Updates;

pub const LATEST_KEY: &str = "wireup:update:latest";

pub const STATE_KEY: &str = "wireup:update:state";

pub const HELD_BACK_KEY: &str = "wireup:update:held-back";

pub const HELD_BACK_ALERT_HOURS: i64 = 24;

pub const CHECKSUMS: &str = "SHA256SUMS";

pub const SIGNATURE: &str = "SHA256SUMS.sig";

const DEFAULT_REPOSITORY: &str = "wire-up-dev/wire-up-rs";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ReleaseNotes {
    pub version: String,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Latest {
    pub version: Option<String>,
    pub checked_at: Option<Timestamp>,
    pub notes: Vec<ReleaseNotes>,
    pub failed: bool,
    pub held_back: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct UpdateState {
    pub status: String,
    pub tag: Option<String>,
    pub step: Option<String>,
    pub output: Option<String>,
    pub site_down: bool,
    pub rolled_back_to: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

pub fn current_version() -> String {
    format!("v{}", env!("CARGO_PKG_VERSION"))
}

pub fn rust_version() -> String {
    format!("v{}", env!("WIREUP_RUST_VERSION"))
}

pub fn repository() -> String {
    laravel::config()
        .section::<Updates>()
        .repository
        .clone()
        .map(|repository| repository.trim().trim_matches('/').to_owned())
        .filter(|repository| !repository.is_empty())
        .unwrap_or_else(|| DEFAULT_REPOSITORY.to_owned())
}

pub fn platform() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

pub fn archive_name() -> String {
    format!("wireup-{}.tar.gz", platform())
}

pub fn parse_version(tag: &str) -> Option<(u64, u64, u64)> {
    let mut parts = tag.strip_prefix('v')?.split('.');
    let version = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );

    parts.next().is_none().then_some(version)
}

pub fn is_newer(tag: &str, than: &str) -> bool {
    match (parse_version(tag), parse_version(than)) {
        (Some(tag), Some(than)) => tag > than,
        _ => false,
    }
}

pub fn note_lines(body: &str) -> Vec<String> {
    body.lines()
        .map(|line| line.trim().trim_start_matches(['-', '*', ' ']).trim().to_owned())
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

pub async fn check() -> Latest {
    let current = current_version();
    let url = format!("https://api.github.com/repos/{}/releases?per_page=30", repository());
    let response = client::get(&url)
        .header("accept", "application/vnd.github+json")
        .header("user-agent", "Wire Up")
        .timeout(15.seconds())
        .send()
        .await;

    let releases = match response {
        Ok(response) if response.successful() => serde_json::from_str::<Vec<Release>>(&response.text()).ok(),
        _ => None,
    };

    let mut latest = Latest {
        checked_at: Some(laravel::now().timestamp()),
        failed: releases.is_none(),
        ..Latest::default()
    };

    if let Some(mut releases) = releases {
        releases.retain(|release| !release.draft && !release.prerelease && parse_version(&release.tag_name).is_some());
        releases.sort_by_key(|release| std::cmp::Reverse(parse_version(&release.tag_name)));

        let archive = archive_name();
        let ready = |release: &Release| {
            [archive.as_str(), CHECKSUMS, SIGNATURE]
                .iter()
                .all(|name| release.assets.iter().any(|asset| asset.name == *name))
        };

        let newest = releases.first().map(|release| release.tag_name.clone());
        let installable = releases
            .iter()
            .find(|release| ready(release))
            .map(|release| release.tag_name.clone());

        latest.held_back = newest.filter(|newest| installable.as_ref() != Some(newest) && is_newer(newest, &current));
        latest.version = installable.or_else(|| (!releases.is_empty()).then(|| current.clone()));

        if let Some(version) = latest.version.clone().filter(|version| is_newer(version, &current)) {
            latest.notes = releases
                .iter()
                .filter(|release| is_newer(&release.tag_name, &current) && !is_newer(&release.tag_name, &version))
                .map(|release| ReleaseNotes {
                    version: release.tag_name.clone(),
                    notes: note_lines(release.body.as_deref().unwrap_or_default()),
                })
                .collect();
        }
    }

    if !latest.failed {
        track_held_back(latest.held_back.as_deref()).await;
    }

    if latest.failed {
        let previous = cached().await;
        latest.version = previous.version;
        latest.notes = previous.notes;
        latest.held_back = previous.held_back;
    }

    let _ = cache::put(LATEST_KEY, &latest, 3650.days()).await;

    latest
}

#[derive(Serialize, Deserialize)]
struct HeldBack {
    tag: String,
    since: Timestamp,
}

async fn track_held_back(tag: Option<&str>) {
    let Some(tag) = tag else {
        let _ = cache::forget(HELD_BACK_KEY).await;

        return;
    };

    let now = laravel::now().timestamp();
    let since = cache::get::<HeldBack>(HELD_BACK_KEY)
        .await
        .ok()
        .flatten()
        .filter(|held| held.tag == tag)
        .map_or(now, |held| held.since);
    let _ = cache::put(
        HELD_BACK_KEY,
        &HeldBack {
            tag: tag.to_owned(),
            since,
        },
        3650.days(),
    )
    .await;

    if now.as_second() - since.as_second() > HELD_BACK_ALERT_HOURS * 3600 {
        laravel::report(laravel::Error::msg(format!(
            "Wire Up {tag} came out more than a day ago, but its release files are still not signed, so this site is not offering it. Sign them with: scripts/sign-release.sh {tag}"
        )));
    }
}

pub async fn cached() -> Latest {
    cache::get::<Latest>(LATEST_KEY)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub async fn available() -> Option<String> {
    cached()
        .await
        .version
        .filter(|version| is_newer(version, &current_version()))
}

pub async fn state() -> UpdateState {
    let Ok(Some(Value::Object(raw))) = cache::get::<Value>(STATE_KEY).await else {
        return UpdateState {
            status: "idle".to_owned(),
            ..UpdateState::default()
        };
    };

    let text = |key: &str| raw.get(key).and_then(Value::as_str).map(str::to_owned);
    let mut status = text("status").unwrap_or_else(|| "idle".to_owned());
    let at = text("at").and_then(|at| at.parse::<Timestamp>().ok());

    if let Some(at) = at {
        let now = laravel::now().timestamp();
        let pending_since = now.checked_sub(10.minutes()).unwrap_or(now);
        let running_since = now.checked_sub(30.minutes()).unwrap_or(now);

        let running_too_long =
            status == "running" && at < running_since && crate::services::updater::ServerLock::try_acquire().is_some();

        if (status == "pending" && at < pending_since) || running_too_long {
            status = "stalled".to_owned();
        }
    }

    UpdateState {
        site_down: raw
            .get("site_down")
            .and_then(Value::as_bool)
            .unwrap_or(status == "failed"),
        status,
        tag: text("tag"),
        step: text("step"),
        output: text("output"),
        rolled_back_to: text("rolled_back_to"),
    }
}

pub async fn updating() -> bool {
    matches!(state().await.status.as_str(), "pending" | "running")
}

pub async fn write_state(
    status: &str,
    tag: &str,
    step: Option<&str>,
    output: Option<&str>,
    site_down: bool,
    rolled_back_to: Option<&str>,
) -> laravel::Result<()> {
    let state = json!({
        "status": status,
        "tag": tag,
        "step": step,
        "output": output,
        "at": laravel::now().timestamp().to_string(),
        "site_down": site_down,
        "rolled_back_to": rolled_back_to,
    });

    cache::put(STATE_KEY, &state, 3650.days()).await?;

    Ok(())
}

pub async fn queue_update(tag: &str) -> laravel::Result<()> {
    write_state("pending", tag, None, None, false, None).await?;
    crate::jobs::RunSystemUpdate { tag: tag.to_owned() }.dispatch().await?;

    Ok(())
}

pub async fn may_start() -> bool {
    matches!(state().await.status.as_str(), "idle" | "finished")
        && crate::services::updater::ServerLock::try_acquire().is_some()
}

pub async fn clear_state() -> laravel::Result<()> {
    cache::forget(STATE_KEY).await?;

    Ok(())
}
