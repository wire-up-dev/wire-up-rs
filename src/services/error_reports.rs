use laravel::context::{self, Context};
use laravel::db::Json;
use laravel::errors::Errors;
use laravel::mail::{self, Address, Mailable, Message};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::view::{data, view};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::localization::{t, t_with};
use crate::models::{ErrorLog, short_type};
use crate::services::activity_log::USER_KEY;
use crate::services::mail_frame::{self, MailFrame};
use crate::services::site_settings::SiteSettings;
use crate::services::{mailer, public_url_guard, updates};

pub const MAX_PER_HOUR: u32 = 20;
const TRACE_FRAMES: usize = 30;
const REPORTED_FRAMES: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedError {
    pub r#type: String,
    pub message: String,
    pub file: String,
    pub line: u32,
    pub address: Option<String>,
    pub user_id: Option<i64>,
    pub trace: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Routes {
    pub email: Option<String>,
    pub slack: Option<String>,
}

impl Routes {
    pub fn is_empty(&self) -> bool {
        self.email.is_none() && self.slack.is_none()
    }
}

struct Report {
    r#type: String,
    message: String,
    file: String,
    line: u32,
    address: Option<String>,
    user_id: Option<i64>,
    occurrences: u32,
    version: String,
    time: String,
    trace: Vec<String>,
    link: Option<String>,
}

pub fn install(errors: &mut Errors) {
    errors.report_all(|error| {
        if Context::current().is_none() {
            return;
        }
        let captured = capture(error);
        let recorded = laravel::task::background(async move {
            crate::services::sentry::report(&captured).await;
            if let Err(error) = record(captured).await {
                tracing::warn!(%error, "the error log could not record an error");
            }
            Ok(())
        });
        if let Err(error) = recorded {
            tracing::warn!(%error, "the error log could not start recording an error");
        }
    });
}

pub fn capture(error: &laravel::Error) -> CapturedError {
    let text = error.to_string();
    let (r#type, message, location) = match text.strip_prefix("panic at ").and_then(split_panic) {
        Some((location, message)) => ("panic".to_owned(), message, Some(location)),
        None => (error.type_name().to_owned(), text.clone(), None),
    };
    let (file, line) = location
        .or_else(|| {
            error
                .location()
                .map(|location| (relative(location.file()).to_owned(), location.line()))
        })
        .unwrap_or_else(|| ("unknown".to_owned(), 0));

    let mut trace: Vec<String> = error
        .chain()
        .skip(1)
        .map(|cause| format!("Caused by: {cause}"))
        .collect();
    if let Some(backtrace) = error.backtrace() {
        trace.extend(frames(&backtrace.to_string()));
    }
    trace.truncate(TRACE_FRAMES);

    CapturedError {
        r#type,
        message: limit(message.trim(), 5000),
        file: limit(&file, 250),
        line,
        address: address(),
        user_id: context::get_hidden::<i64>(USER_KEY),
        trace,
    }
}

fn split_panic(rest: &str) -> Option<((String, u32), String)> {
    let (location, message) = rest.split_once(": ")?;
    let mut parts = location.rsplitn(3, ':');
    let _column = parts.next()?;
    let line = parts.next()?.parse().ok()?;
    let file = parts.next()?;

    Some(((relative(file).to_owned(), line), message.to_owned()))
}

fn relative(file: &str) -> &str {
    if let Some((_, path)) = file.split_once("/registry/src/") {
        return path.split_once('/').map_or(path, |(_, crate_path)| crate_path);
    }
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/");

    file.strip_prefix(root).unwrap_or(file)
}

fn frames(backtrace: &str) -> Vec<String> {
    let mut frames = Vec::new();
    let mut function: Option<&str> = None;

    for line in backtrace.lines().map(str::trim) {
        if let Some(path) = line.strip_prefix("at ") {
            if let Some(name) = function.take()
                && !path.contains("/rustc/")
                && !path.contains("/.cargo/")
            {
                let path = relative(path.trim_start_matches("./"));
                let location = path.rsplit_once(':').map_or(path, |(file_line, _)| file_line);
                frames.push(format!("{location} {name}()"));
            }
        } else if let Some((_, name)) = line.split_once(": ") {
            function = Some(name.split("::{{closure}}").next().unwrap_or(name));
        }
    }

    frames
}

const ADDRESS_KEY: &str = "error_reports.address";

pub fn remember_address(method: &str, url: &str) {
    let url = url.split(['?', '#']).next().unwrap_or(url);
    context::add_hidden(ADDRESS_KEY, format!("{method} {url}"));
}

fn address() -> Option<String> {
    context::get_hidden::<String>(ADDRESS_KEY)
}

fn limit(text: &str, max: usize) -> String {
    if text.chars().count() > max {
        format!("{}…", text.chars().take(max - 1).collect::<String>())
    } else {
        text.to_owned()
    }
}

pub fn fingerprint(r#type: &str, file: &str, line: u32) -> String {
    let digest = Sha256::digest(format!("{type}|{file}|{line}").as_bytes());

    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn context_values() -> Json<Map<String, Value>> {
    Json(Map::from_iter([
        ("version".to_owned(), Value::from(env!("CARGO_PKG_VERSION"))),
        (
            "environment".to_owned(),
            Value::from(laravel::config().app.env.to_string()),
        ),
    ]))
}

pub async fn record(captured: CapturedError) -> laravel::Result<ErrorLog> {
    let fingerprint = fingerprint(&captured.r#type, &captured.file, captured.line);

    match store(captured.clone(), &fingerprint).await {
        Ok((error, reopened)) => {
            report_if_due(&saved_report(&error), &fingerprint, reopened).await;

            Ok(error)
        }
        Err(failure) => {
            report_if_due(&unsaved_report(captured), &fingerprint, false).await;

            Err(failure)
        }
    }
}

async fn report_if_due(report: &Report, fingerprint: &str, reopened: bool) {
    let Ok(settings) = SiteSettings::current().await else {
        return;
    };
    let routes = routes(&settings);

    if !routes.is_empty() && !updates::updating().await && (reopened || first_in_an_hour(fingerprint).await) {
        deliver(report, &routes).await;
    }
}

async fn store(captured: CapturedError, fingerprint: &str) -> laravel::Result<(ErrorLog, bool)> {
    let existing = ErrorLog::query()
        .filter(ErrorLog::fingerprint.eq(fingerprint.to_owned()))
        .first()
        .await?;
    let reopened = existing.as_ref().is_some_and(ErrorLog::is_resolved);

    let id = match existing {
        Some(error) => {
            update!(ErrorLog::query().filter(ErrorLog::id.eq(error.id)) {
                message: captured.message,
                address: captured.address,
                user_id: captured.user_id,
                trace: Json(captured.trace),
                context: context_values(),
                occurrences: error.occurrences + 1,
                last_seen_at: laravel::now(),
                resolved_at: None::<laravel::time::Timestamp>,
                resolved_by: None::<i64>,
            })
            .await?;
            error.id
        }
        None => {
            create!(ErrorLog {
                fingerprint: fingerprint.to_owned(),
                r#type: captured.r#type,
                message: captured.message,
                file: captured.file,
                line: captured.line,
                address: captured.address,
                user_id: captured.user_id,
                trace: Json(captured.trace),
                context: context_values(),
                occurrences: 1u32,
                last_seen_at: laravel::now(),
            })
            .await?
            .id
        }
    };
    let error = ErrorLog::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    Ok((error, reopened))
}

async fn first_in_an_hour(fingerprint: &str) -> bool {
    let first = laravel::cache::add(&format!("error-report:{fingerprint}"), true, 1.hours())
        .await
        .unwrap_or(false);

    first
        && matches!(
            rate_limit::attempt("error-reports", Limit::per_hour(MAX_PER_HOUR)).await,
            Ok(Ok(_))
        )
}

pub fn routes(settings: &SiteSettings) -> Routes {
    let filled = |key: &str| Some(settings.string(key).trim().to_owned()).filter(|value| !value.is_empty());

    Routes {
        email: filled("error_report_email"),
        slack: filled("error_report_slack_webhook_url"),
    }
}

pub fn error_log_url(id: i64) -> String {
    format!(
        "{}/admin/settings/errors?error={id}",
        laravel::config().app.url.trim_end_matches('/')
    )
}

fn saved_report(error: &ErrorLog) -> Report {
    Report {
        r#type: error.r#type.clone(),
        message: error.message.clone(),
        file: error.file.clone(),
        line: error.line,
        address: error.address.clone(),
        user_id: error.user_id,
        occurrences: error.occurrences,
        version: error.version_line(),
        time: error.last_seen_at.strftime("%Y-%m-%d %H:%M:%S").to_string(),
        trace: error.trace.0.clone(),
        link: Some(error_log_url(error.id)),
    }
}

fn unsaved_report(captured: CapturedError) -> Report {
    Report {
        r#type: captured.r#type,
        message: captured.message,
        file: captured.file,
        line: captured.line,
        address: captured.address,
        user_id: captured.user_id,
        occurrences: 1,
        version: format!(
            "Wire Up {} · Rust · {}",
            env!("CARGO_PKG_VERSION"),
            laravel::config().app.env
        ),
        time: laravel::now().strftime("%Y-%m-%d %H:%M:%S").to_string(),
        trace: captured.trace,
        link: None,
    }
}

pub async fn send_test(routes: &Routes) -> Vec<String> {
    let captured = capture(&laravel::Error::msg(
        t("This is a test error report. Error reports are working.").await,
    ));

    deliver(&unsaved_report(captured), routes).await
}

async fn deliver(report: &Report, routes: &Routes) -> Vec<String> {
    let brand = match SiteSettings::current().await {
        Ok(settings) => settings.brand_name(),
        Err(_) => laravel::config().app.name.clone(),
    };
    let subject = t_with(
        "Error on :site: :type",
        &[("site", &brand), ("type", short_type(&report.r#type))],
    )
    .await;
    let details = details(report).await;
    let mut failures = Vec::new();

    if let Some(email) = &routes.email {
        let message = ErrorReportEmail {
            frame: mail_frame::current().await,
            recipient: email.clone(),
            from: Address::new(laravel::config().mail.from.email().to_owned()).with_name(brand.clone()),
            subject: subject.clone(),
            data: json!({
                "type": short_type(&report.r#type),
                "message": limit(&report.message, 1000),
                "details": details.iter().map(|(label, value)| json!({ "label": label, "value": value })).collect::<Vec<_>>(),
                "link": report.link,
                "link_label": t("Open the error log").await,
                "trace_label": t("Stack trace:").await,
                "trace": report.trace.iter().take(REPORTED_FRAMES).collect::<Vec<_>>(),
            }),
        };
        if let Err(error) = mail::send(message).await {
            failures.push(mailer::reason(&error));
        }
    }

    if let Some(url) = &routes.slack {
        let payload = slack_payload(report, &subject, &details).await;
        if let Err(error) = public_url_guard::post_json(url, &payload, 10).await {
            failures.push(error.to_string());
        }
    }

    failures
}

async fn details(report: &Report) -> Vec<(String, String)> {
    vec![
        (t("Where").await, format!("{}:{}", report.file, report.line)),
        (
            t("Address").await,
            match &report.address {
                Some(address) => address.clone(),
                None => t("Command line or queue").await,
            },
        ),
        (
            t("Signed in").await,
            match report.user_id {
                Some(id) => t_with("User #:id", &[("id", &id.to_string())]).await,
                None => t("No").await,
            },
        ),
        (t("Occurrences").await, report.occurrences.to_string()),
        (t("Version").await, report.version.clone()),
        (t("Time").await, report.time.clone()),
    ]
}

fn slack_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

async fn slack_payload(report: &Report, subject: &str, details: &[(String, String)]) -> Value {
    let lines: Vec<String> = details
        .iter()
        .map(|(label, value)| format!("*{label}:* {}", slack_escape(value)))
        .collect();
    let trace: Vec<&str> = report.trace.iter().take(REPORTED_FRAMES).map(String::as_str).collect();
    let mut blocks = vec![
        json!({ "type": "header", "text": { "type": "plain_text", "text": limit(subject, 150), "emoji": true } }),
        json!({ "type": "section", "text": { "type": "mrkdwn", "text": format!("*{}*\n{}", slack_escape(&report.r#type), slack_escape(&limit(&report.message, 1000))) } }),
        json!({ "type": "section", "text": { "type": "mrkdwn", "text": lines.join("\n") } }),
    ];
    if !trace.is_empty() {
        blocks.push(json!({ "type": "section", "text": { "type": "mrkdwn", "text": format!("```\n{}\n```", slack_escape(&trace.join("\n"))) } }));
    }
    if let Some(link) = &report.link {
        blocks.push(json!({
            "type": "actions",
            "elements": [{
                "type": "button",
                "text": { "type": "plain_text", "text": t("Open the error log").await, "emoji": true },
                "url": link,
            }],
        }));
    }

    json!({ "text": subject, "blocks": blocks })
}

pub struct ErrorReportEmail {
    recipient: String,
    from: Address,
    subject: String,
    frame: MailFrame,
    data: Value,
}

impl Mailable for ErrorReportEmail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .from(self.from.clone())
            .to(self.recipient.as_str())
            .subject(self.subject.clone())
            .view(view(
                "mail.error-report",
                data! { frame => self.frame, report => self.data },
            )))
    }
}

pub async fn prune() -> laravel::Result<u64> {
    ErrorLog::query()
        .filter(ErrorLog::last_seen_at.lt(laravel::now() - ErrorLog::DAYS_KEPT.days()))
        .delete()
        .await
}
