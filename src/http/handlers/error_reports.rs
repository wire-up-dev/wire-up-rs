use laravel::auth::Auth;
use laravel::db::Builder;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Value, json};

use crate::http::handlers::content_list::counted;
use crate::http::handlers::pages::{BulkAction, PER_PAGE};
use crate::http::handlers::users::{authorize, toast};
use crate::localization::{t, t_with};
use crate::models::{ErrorLog, User};
use crate::services::search_words::every_word;
use crate::services::site_settings::SiteSettings;
use crate::services::{error_reports, settings, site_forms, viewer_clock};

const DEVELOPER: &str = "developer";
const TEST_LIMIT: Limit = Limit::per_minute(5);
const SLACK_PREFIX: &str = "https://hooks.slack.com/";

#[laravel::input]
#[validate(anyone)]
pub struct ErrorReportSettings {
    error_report_email: Option<String>,
    error_report_slack_webhook_url: Option<String>,
}

#[laravel::query]
pub struct ErrorFilters {
    #[default]
    q: String,
    #[default]
    status: String,
    #[default]
    error: Option<i64>,
}

fn slack_hint(saved: &str) -> String {
    if saved.is_empty() {
        return String::new();
    }
    let tail: String = saved
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    format!("https://hooks.slack.com/services/…{tail}")
}

fn is_slack_url(url: &str) -> bool {
    url.starts_with(SLACK_PREFIX)
        && url.len() > SLACK_PREFIX.len()
        && !url.chars().any(char::is_whitespace)
        && laravel::http::client::reqwest::Url::parse(url).is_ok()
}

pub async fn edit(auth: Auth<User>) -> laravel::Result<InertiaPage> {
    let user = authorize(&auth, DEVELOPER).await?;
    let settings = SiteSettings::current().await?;

    Ok(inertia::render(
        "Settings/ErrorReports",
        props! {
            email => settings.string("error_report_email"),
            slack_hint => slack_hint(settings.string("error_report_slack_webhook_url").trim()),
            email_placeholder => user.email,
        },
    ))
}

pub async fn update(auth: Auth<User>, form: ValidRequest<ErrorReportSettings>) -> laravel::Result<Redirect> {
    authorize(&auth, DEVELOPER).await?;
    let email = form.error_report_email.as_deref().unwrap_or_default().trim().to_owned();
    let slack = form
        .error_report_slack_webhook_url
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_owned();
    let mut errors = InvalidInput::new();

    if email.chars().count() > 255 {
        errors.add("error_report_email", t("The email address is too long.").await);
    } else if !email.is_empty() && !site_forms::is_email(&email) {
        errors.add("error_report_email", t("Enter a valid email address.").await);
    }
    if slack.chars().count() > 500 {
        errors.add(
            "error_report_slack_webhook_url",
            t("Enter a valid Slack incoming webhook URL.").await,
        );
    } else if !slack.is_empty() && !is_slack_url(&slack) {
        errors.add(
            "error_report_slack_webhook_url",
            t("Enter a valid Slack incoming webhook URL, like https://hooks.slack.com/services/…").await,
        );
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let mut values = vec![("error_report_email".to_owned(), json!(email))];
    if !slack.is_empty() {
        values.push(("error_report_slack_webhook_url".to_owned(), json!(slack)));
    }
    settings::update(values).await?;

    Ok(Redirect::back().with(
        "toast",
        toast(t("Error reports have been updated.").await, "success", None),
    ))
}

pub async fn remove_slack(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, DEVELOPER).await?;
    settings::update([("error_report_slack_webhook_url".to_owned(), json!(""))]).await?;

    Ok(Redirect::back().with("toast", toast(t("Slack webhook removed.").await, "success", None)))
}

pub async fn send_test(auth: Auth<User>) -> laravel::Result<Redirect> {
    let user = authorize(&auth, DEVELOPER).await?;
    let routes = error_reports::routes(&SiteSettings::current().await?);

    if routes.is_empty() {
        return Ok(Redirect::back().with(
            "toast",
            toast(
                t("Save an email address or a Slack webhook first.").await,
                "warning",
                None,
            ),
        ));
    }

    let key = format!("error-report-test:{}", user.id);
    if rate_limit::check(&key, TEST_LIMIT).await?.is_err() {
        return Ok(Redirect::back().with(
            "toast",
            toast(
                t("That’s a lot of tests. Please wait a moment and try again.").await,
                "warning",
                None,
            ),
        ));
    }
    rate_limit::hit(&key, TEST_LIMIT).await?;

    let failures = error_reports::send_test(&routes).await;
    let message = if failures.is_empty() {
        toast(t("Test report sent.").await, "success", None)
    } else {
        let reason: String = failures.join(" ").chars().take(200).collect();
        toast(
            t_with("The test report could not be sent: :reason", &[("reason", &reason)]).await,
            "danger",
            None,
        )
    };

    Ok(Redirect::back().with("toast", message))
}

fn status_of(filters: &ErrorFilters) -> &str {
    match filters.status.as_str() {
        "resolved" => "resolved",
        "all" => "all",
        _ => "",
    }
}

fn errors_query(filters: &ErrorFilters) -> Builder<ErrorLog> {
    let mut query = ErrorLog::query();

    match status_of(filters) {
        "" => query = query.filter(ErrorLog::resolved_at.is_null()),
        "resolved" => query = query.filter(ErrorLog::resolved_at.is_not_null()),
        _ => {}
    }
    let search = filters.q.trim();
    if !search.is_empty() {
        query = query.filter(every_word(search, |word| {
            let pattern = format!("%{word}%");

            ErrorLog::r#type.like(pattern.clone())
                | ErrorLog::message.like(pattern.clone())
                | ErrorLog::file.like(pattern.clone())
                | ErrorLog::address.like(pattern)
        }));
    }

    query
        .order_by(ErrorLog::last_seen_at.desc())
        .order_by(ErrorLog::id.desc())
}

async fn person(id: Option<i64>, viewer: &User) -> laravel::Result<Option<String>> {
    let Some(id) = id else {
        return Ok(None);
    };

    Ok(Some(match User::find(id).await? {
        Some(user) => user.visible_name(Some(viewer)).await?,
        None => t_with("User #:id", &[("id", &id.to_string())]).await,
    }))
}

async fn details(error: &ErrorLog, viewer: &User) -> laravel::Result<Value> {
    Ok(json!({
        "id": error.id,
        "type": error.r#type,
        "message": error.message,
        "where": format!("{}:{}", error.file, error.line),
        "address": error.address,
        "user": person(error.user_id, viewer).await?,
        "occurrences": error.occurrences,
        "first_seen": viewer_clock::shown(error.created_at),
        "last_seen": viewer_clock::shown(error.last_seen_at),
        "version": error.version_line(),
        "resolved": error.resolved_at.map(viewer_clock::shown),
        "resolver": person(error.resolved_by, viewer).await?,
        "trace": error.trace.0,
        "prompt": error.prompt_text(),
    }))
}

pub async fn index(auth: Auth<User>, Query(filters): Query<ErrorFilters>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, DEVELOPER).await?;
    let paginator = errors_query(&filters).paginate(PER_PAGE).await?.with_query_string();

    let rows: Vec<Value> = paginator
        .items()
        .iter()
        .map(|error| {
            json!({
                "id": error.id,
                "type": error.short_type(),
                "message": error.message,
                "where": format!("{}:{}", error.file, error.line),
                "occurrences": error.occurrences,
                "last_seen": viewer_clock::shown(error.last_seen_at),
                "resolved": error.is_resolved(),
            })
        })
        .collect();
    let mut errors = serde_json::to_value(paginator.map(|error| error.id))?;
    errors["data"] = Value::Array(rows);

    let viewing = match filters.error {
        Some(id) => match ErrorLog::find(id).await? {
            Some(error) => Some(details(&error, &viewer).await?),
            None => None,
        },
        None => None,
    };

    Ok(inertia::render(
        "Settings/Errors",
        props! {
            errors => errors,
            filters => json!({ "q": filters.q, "status": status_of(&filters) }),
            viewing => viewing,
        },
    ))
}

async fn set_resolved(error: &ErrorLog, resolver: Option<&User>) -> laravel::Result<bool> {
    if error.is_resolved() == resolver.is_some() {
        return Ok(false);
    }

    update!(ErrorLog::query().filter(ErrorLog::id.eq(error.id)) {
        resolved_at: resolver.map(|_| laravel::now()),
        resolved_by: resolver.map(|user| user.id),
    })
    .await?;

    Ok(true)
}

async fn find(id: i64) -> laravel::Result<ErrorLog> {
    ErrorLog::find(id).await?.ok_or_else(|| laravel::abort(404))
}

pub async fn resolve(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let user = authorize(&auth, DEVELOPER).await?;
    set_resolved(&find(id).await?, Some(&user)).await?;

    Ok(Redirect::back().with("toast", toast(t("Error marked as resolved.").await, "success", None)))
}

pub async fn reopen(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, DEVELOPER).await?;
    set_resolved(&find(id).await?, None).await?;

    Ok(Redirect::back().with("toast", toast(t("Error reopened.").await, "success", None)))
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, DEVELOPER).await?;
    find(id).await?.delete().await?;

    Ok(Redirect::to("/admin/settings/errors").with("toast", toast(t("Error deleted.").await, "success", None)))
}

pub async fn bulk(auth: Auth<User>, form: ValidRequest<BulkAction>) -> laravel::Result<Redirect> {
    let user = authorize(&auth, DEVELOPER).await?;
    let selected = ErrorLog::query()
        .filter(ErrorLog::id.is_in(form.ids.clone()))
        .get()
        .await?;

    let text = match form.action.as_str() {
        "resolve" => {
            let mut count = 0;
            for error in &selected {
                if set_resolved(error, Some(&user)).await? {
                    count += 1;
                }
            }
            counted(
                count,
                "The selected errors are already resolved.",
                ":count error marked as resolved.",
                ":count errors marked as resolved.",
                "",
            )
            .await
        }
        "reopen" => {
            let mut count = 0;
            for error in &selected {
                if set_resolved(error, None).await? {
                    count += 1;
                }
            }
            counted(
                count,
                "The selected errors are already open.",
                ":count error reopened.",
                ":count errors reopened.",
                "",
            )
            .await
        }
        "delete" => {
            let count = selected.len();
            for error in selected {
                error.delete().await?;
            }
            counted(
                count,
                "No errors deleted.",
                ":count error deleted.",
                ":count errors deleted.",
                "",
            )
            .await
        }
        _ => return Err(laravel::abort(422)),
    };

    Ok(Redirect::back().with("toast", toast(text, "success", None)))
}
