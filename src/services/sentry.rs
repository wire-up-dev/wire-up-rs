use laravel::http::client;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

use crate::config::services::Sentry;
use crate::services::error_reports::CapturedError;
use crate::services::site_bundle::app_version;
use crate::services::site_settings::SiteSettings;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dsn {
    pub public_key: String,
    pub envelope_url: String,
    raw: String,
}

impl Dsn {
    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        let (scheme, rest) = raw.split_once("://")?;
        if !matches!(scheme, "http" | "https") {
            return None;
        }
        let (credentials, location) = rest.split_once('@')?;
        let public_key = credentials.split(':').next().filter(|key| !key.is_empty())?;
        let (host, path) = location.split_once('/')?;
        let (prefix, project) = match path.trim_end_matches('/').rsplit_once('/') {
            Some((prefix, project)) => (format!("/{prefix}"), project),
            None => (String::new(), path.trim_end_matches('/')),
        };
        if host.is_empty() || project.is_empty() || !project.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }

        Some(Self {
            public_key: public_key.to_owned(),
            envelope_url: format!("{scheme}://{host}{prefix}/api/{project}/envelope/"),
            raw: raw.to_owned(),
        })
    }

    pub fn hint(&self) -> String {
        format!("https://…@{}", self.raw.split_once('@').map_or("", |(_, rest)| rest))
    }
}

pub fn configured(settings: &SiteSettings) -> Option<Dsn> {
    let saved = settings.string("sentry_dsn");
    let raw = if saved.trim().is_empty() {
        laravel::config().section::<Sentry>().dsn.clone().unwrap_or_default()
    } else {
        saved
    };

    Dsn::parse(&raw)
}

pub fn traces_sample_rate_text(settings: &SiteSettings) -> String {
    match settings.get("sentry_traces_sample_rate") {
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::String(text)) => text.trim().to_owned(),
        _ => String::new(),
    }
}

pub fn traces_sample_rate(settings: &SiteSettings) -> f64 {
    traces_sample_rate_text(settings)
        .parse::<f64>()
        .ok()
        .filter(|rate| (0.0..=1.0).contains(rate))
        .unwrap_or(0.0)
}

pub fn event_id() -> String {
    laravel::str::uuid().simple().to_string()
}

pub fn error_event(captured: &CapturedError) -> Value {
    let frames = captured
        .trace
        .iter()
        .rev()
        .map(|frame| json!({ "function": frame, "in_app": true }))
        .chain([json!({ "filename": captured.file, "lineno": captured.line, "in_app": true })])
        .collect::<Vec<_>>();

    json!({
        "event_id": event_id(),
        "timestamp": unix(laravel::now().timestamp()),
        "level": "error",
        "platform": "native",
        "logger": "wireup",
        "environment": laravel::config().app.env.to_string(),
        "release": format!("wireup@{}", app_version()),
        "exception": { "values": [{
            "type": captured.r#type,
            "value": captured.message,
            "stacktrace": { "frames": frames },
        }] },
        "request": captured.address.as_ref().map(|address| json!({ "url": address })),
        "user": captured.user_id.map(|id| json!({ "id": id.to_string() })),
    })
}

pub fn transaction_event(name: &str, started: Timestamp, finished: Timestamp, status: u16) -> Value {
    let trace_id = event_id();
    let span_id = trace_id[..16].to_owned();

    json!({
        "event_id": event_id(),
        "type": "transaction",
        "transaction": name,
        "start_timestamp": unix(started),
        "timestamp": unix(finished),
        "platform": "native",
        "environment": laravel::config().app.env.to_string(),
        "release": format!("wireup@{}", app_version()),
        "contexts": { "trace": {
            "trace_id": trace_id,
            "span_id": span_id,
            "op": "http.server",
            "status": if status >= 500 { "internal_error" } else { "ok" },
        } },
        "tags": { "http.status_code": status.to_string() },
    })
}

pub async fn send(dsn: &Dsn, event: &Value) -> Result<String, String> {
    let event_id = event["event_id"].as_str().unwrap_or_default().to_owned();
    let kind = if event["type"] == "transaction" {
        "transaction"
    } else {
        "event"
    };
    let envelope = format!(
        "{}\n{}\n{}\n",
        json!({ "event_id": event_id, "dsn": dsn.raw, "sent_at": laravel::now().timestamp().to_string() }),
        json!({ "type": kind }),
        event,
    );
    let auth = format!(
        "Sentry sentry_version=7, sentry_client=wireup/{}, sentry_key={}",
        app_version(),
        dsn.public_key
    );

    let response = client::post(&dsn.envelope_url)
        .header("x-sentry-auth", auth)
        .body(envelope, "application/x-sentry-envelope")
        .timeout(10.seconds())
        .send()
        .await
        .map_err(|error| error.to_string().chars().take(200).collect::<String>())?;

    if response.successful() {
        Ok(event_id)
    } else {
        Err(response.text().trim().chars().take(200).collect())
    }
}

pub async fn report(captured: &CapturedError) {
    let Ok(settings) = SiteSettings::current().await else {
        return;
    };
    if let Some(dsn) = configured(&settings)
        && let Err(reason) = send(&dsn, &error_event(captured)).await
    {
        tracing::warn!(%reason, "Sentry did not take an error event");
    }
}

fn unix(timestamp: Timestamp) -> f64 {
    timestamp.as_millisecond() as f64 / 1000.0
}
