use laravel::cache;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const CACHE_KEY: &str = "wireup:transfer:state";

const OUTPUT_LIMIT: usize = 2000;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct TransferState {
    pub status: String,
    pub bundle: Option<String>,
    pub step: Option<String>,
    pub output: Option<String>,
    pub at: Option<Timestamp>,
}

pub async fn state() -> TransferState {
    let Ok(Some(Value::Object(raw))) = cache::get::<Value>(CACHE_KEY).await else {
        return TransferState {
            status: "idle".to_owned(),
            ..TransferState::default()
        };
    };

    let text = |key: &str| raw.get(key).and_then(Value::as_str).map(str::to_owned);
    let mut status = text("status").unwrap_or_else(|| "idle".to_owned());
    let at = text("at").and_then(|at| at.parse::<Timestamp>().ok());

    if let Some(at) = at {
        let now = laravel::now().timestamp();
        let pending_since = now.checked_sub(10.minutes()).unwrap_or(now);
        let running_since = now.checked_sub(30.minutes()).unwrap_or(now);

        if (status == "pending" && at < pending_since) || (status == "running" && at < running_since) {
            status = "stalled".to_owned();
        }
    }

    TransferState {
        status,
        bundle: text("bundle"),
        step: text("step"),
        output: text("output"),
        at,
    }
}

pub async fn importing() -> bool {
    matches!(state().await.status.as_str(), "pending" | "running")
}

pub async fn mark_pending(bundle: &str) -> laravel::Result<()> {
    write("pending", bundle, None, None).await
}

pub async fn mark_running(bundle: &str, step: &str) -> laravel::Result<()> {
    write("running", bundle, Some(step), None).await
}

pub async fn mark_finished(bundle: &str, summary: &str) -> laravel::Result<()> {
    write("finished", bundle, None, Some(summary)).await
}

pub async fn mark_failed(bundle: &str, output: &str) -> laravel::Result<()> {
    let count = output.chars().count();
    let tail = output
        .chars()
        .skip(count.saturating_sub(OUTPUT_LIMIT))
        .collect::<String>();

    write("failed", bundle, None, Some(&tail)).await
}

pub async fn clear_state() -> laravel::Result<()> {
    cache::forget(CACHE_KEY).await?;

    Ok(())
}

async fn write(status: &str, bundle: &str, step: Option<&str>, output: Option<&str>) -> laravel::Result<()> {
    let state = json!({
        "status": status,
        "bundle": bundle,
        "step": step,
        "output": output,
        "at": laravel::now().timestamp().to_string(),
    });

    cache::put(CACHE_KEY, &state, 3650.days()).await?;

    Ok(())
}
