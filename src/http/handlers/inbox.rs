use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::db::{Builder, Condition};
use laravel::http::Download;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::http::handlers::content_list::{counted, sort_direction, titles};
use crate::http::handlers::pages::{BulkAction, PER_PAGE};
use crate::http::handlers::users::{authorize, photo_url, toast};
use crate::jobs::SubscribeToNewsletter;
use crate::localization::{self, t};
use crate::models::{Page, Submission, User};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::search_words::every_word;
use crate::services::site_settings::SiteSettings;
use crate::services::{admin_shell, countries, csv_export, newsletter, submissions, viewer_clock};

const SUMMARY_LENGTH: usize = 160;
pub const INDEX: &str = "/admin/inbox";
pub const DELETED: &str = "Message deleted.";

#[laravel::query]
pub struct InboxFilters {
    #[default]
    q: String,
    #[default]
    status: String,
    #[default]
    sort: String,
    #[default]
    direction: String,
    #[default]
    ids: Vec<i64>,
}

pub fn matching(search: &str) -> Condition {
    every_word(search, |word| {
        let pattern = format!("%{word}%");

        Submission::name.like(pattern.clone())
            | Submission::email.like(pattern.clone())
            | Submission::phone.like(pattern.clone())
            | Submission::form_name.like(pattern.clone())
            | Submission::subject.like(pattern.clone())
            | Submission::message.like(pattern)
    })
}

fn sort_column(sort: &str) -> &'static str {
    match sort {
        "name" => "name",
        "email" => "email",
        _ => "created_at",
    }
}

fn submissions_query(filters: &InboxFilters) -> Builder<Submission> {
    let mut query = Submission::query();

    match filters.status.as_str() {
        "unread" => query = query.filter(Submission::read_at.is_null()),
        "read" => query = query.filter(Submission::read_at.is_not_null()),
        "replied" => query = query.filter(Submission::replied()),
        "not-replied" => query = query.filter(Submission::awaits_reply()),
        _ => {}
    }
    let search = filters.q.trim();
    if !search.is_empty() {
        query = query.filter(matching(search));
    }

    let ascending = sort_direction(&filters.direction) == "asc";
    match (sort_column(&filters.sort), ascending) {
        ("name", true) => query.order_by(Submission::name.asc()),
        ("name", false) => query.order_by(Submission::name.desc()),
        ("email", true) => query.order_by(Submission::email.asc()),
        ("email", false) => query.order_by(Submission::email.desc()),
        (_, true) => query.order_by(Submission::created_at.asc()),
        _ => query.order_by(Submission::created_at.desc()),
    }
}

pub fn label(submission: &Submission) -> String {
    [&submission.name, &submission.email, &submission.form_name]
        .into_iter()
        .flatten()
        .find(|value| !value.is_empty())
        .cloned()
        .unwrap_or_default()
}

async fn mark_read(submission: &Submission, read: bool) -> laravel::Result<bool> {
    if submission.read_at.is_some() == read {
        return Ok(false);
    }

    update!(Submission::query().filter(Submission::id.eq(submission.id)) {
        read_at: read.then(laravel::now),
    })
    .await?;

    Ok(true)
}

async fn delete(submission: Submission) -> laravel::Result<()> {
    let id = submission.id;
    let label: String = label(&submission).chars().take(250).collect();
    submission.delete().await?;

    entry(ActivityEvent::SubmissionDeleted)
        .subject("submission", id, &label)
        .record()
        .await;

    Ok(())
}

async fn find(id: i64) -> laravel::Result<Submission> {
    Submission::find(id).await?.ok_or_else(|| laravel::abort(404))
}

async fn extra_fields(submission: &Submission) -> Vec<(String, String)> {
    let mut fields = Vec::new();

    for (_, field) in submission.ordered_metadata() {
        let label = field.get("label").and_then(Value::as_str).unwrap_or_default();
        let value = match field.get("value") {
            Some(Value::Bool(true)) => t("Yes").await,
            Some(Value::Bool(false)) => t("No").await,
            Some(Value::String(text)) => text.clone(),
            Some(Value::Number(number)) => number.to_string(),
            _ => continue,
        };
        if !label.is_empty() {
            fields.push((label.to_owned(), value));
        }
    }

    fields
}

pub async fn index(auth: Auth<User>, Query(filters): Query<InboxFilters>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "inbox.view").await?;
    let paginator = submissions_query(&filters)
        .paginate(PER_PAGE)
        .await?
        .with_query_string();

    let rows: Vec<Value> = paginator
        .items()
        .iter()
        .map(|submission| {
            json!({
                "id": submission.id,
                "name": submission.name.clone().filter(|name| !name.is_empty()),
                "email": submission.email.clone().filter(|email| !email.is_empty()),
                "form_name": submission.form_name.clone().filter(|form| !form.is_empty()),
                "summary": submission.summary(SUMMARY_LENGTH),
                "read": submission.read_at.is_some(),
                "replied": submission.replied_at().is_some(),
                "can_reply": submission.r#type != Submission::NEWSLETTER,
                "created_at": viewer_clock::shown(submission.created_at),
            })
        })
        .collect();
    let mut submissions = serde_json::to_value(paginator.map(|submission| submission.id))?;
    submissions["data"] = Value::Array(rows);

    Ok(inertia::render(
        "Inbox/Index",
        props! {
            submissions => submissions,
            filters => json!({
                "q": filters.q,
                "status": if matches!(filters.status.as_str(), "read" | "unread" | "replied" | "not-replied") { filters.status.clone() } else { String::new() },
                "sort": sort_column(&filters.sort),
                "direction": sort_direction(&filters.direction),
            }),
            can => json!({ "delete": viewer.may("inbox.delete").await? }),
        },
    ))
}

pub async fn toggle_read(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "inbox.view").await?;
    let submission = find(id).await?;
    mark_read(&submission, submission.read_at.is_none()).await?;

    Ok(Redirect::back())
}

pub async fn toggle_replied(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "inbox.view").await?;
    let submission = find(id).await?;
    submissions::mark_replied(&submission, submission.replied_at().is_none()).await?;

    Ok(Redirect::back())
}

pub async fn bulk(auth: Auth<User>, form: ValidRequest<BulkAction>) -> laravel::Result<Redirect> {
    let ability = if form.action == "delete" {
        "inbox.delete"
    } else {
        "inbox.view"
    };
    authorize(&auth, ability).await?;

    let selected = Submission::query()
        .filter(Submission::id.is_in(form.ids.clone()))
        .get()
        .await?;

    let text = match form.action.as_str() {
        "read" | "unread" => {
            let read = form.action == "read";
            let mut count = 0;
            for submission in &selected {
                if mark_read(submission, read).await? {
                    count += 1;
                }
            }
            if read {
                counted(
                    count,
                    "The selected messages are already read.",
                    ":count message marked as read.",
                    ":count messages marked as read.",
                    "",
                )
                .await
            } else {
                counted(
                    count,
                    "The selected messages are already unread.",
                    ":count message marked as unread.",
                    ":count messages marked as unread.",
                    "",
                )
                .await
            }
        }
        "replied" => {
            let mut count = 0;
            for submission in &selected {
                if submissions::mark_replied(submission, true).await? {
                    count += 1;
                }
            }
            counted(
                count,
                "None of the selected messages needed a reply.",
                ":count message marked as replied.",
                ":count messages marked as replied.",
                "",
            )
            .await
        }
        "delete" => {
            let count = selected.len();
            for submission in selected {
                delete(submission).await?;
            }
            counted(
                count,
                "No messages deleted.",
                ":count message deleted.",
                ":count messages deleted.",
                "",
            )
            .await
        }
        _ => return Err(laravel::abort(422)),
    };

    Ok(Redirect::back().with("toast", toast(text, "success", None)))
}

pub async fn export(auth: Auth<User>, Query(filters): Query<InboxFilters>) -> laravel::Result<Download> {
    authorize(&auth, "inbox.view").await?;

    let mut query = submissions_query(&filters);
    if !filters.ids.is_empty() {
        query = query.filter(Submission::id.is_in(filters.ids.clone()));
    }
    let selected = query.get().await?;
    let page_ids: Vec<i64> = selected.iter().filter_map(|submission| submission.page_id).collect();
    let page_titles = if page_ids.is_empty() {
        BTreeMap::new()
    } else {
        titles::<Page>(&page_ids).await?
    };

    let mut extras = Vec::with_capacity(selected.len());
    let mut labels: Vec<String> = Vec::new();
    for submission in &selected {
        let fields = extra_fields(submission).await;
        for (label, _) in &fields {
            if !labels.contains(label) {
                labels.push(label.clone());
            }
        }
        extras.push(fields.into_iter().collect::<BTreeMap<_, _>>());
    }

    let mut headers = Vec::new();
    for header in ["Date", "Form", "Name", "Email", "Phone", "Subject", "Message"] {
        headers.push(t(header).await);
    }
    headers.extend(labels.iter().cloned());
    headers.push(t("Page").await);
    headers.push(t("Country").await);

    let text = |value: &Option<String>| value.clone().unwrap_or_default();
    let rows: Vec<Vec<String>> = selected
        .iter()
        .zip(&extras)
        .map(|(submission, extra)| {
            let mut row = vec![
                viewer_clock::exported(submission.created_at),
                text(&submission.form_name),
                text(&submission.name),
                text(&submission.email),
                text(&submission.phone),
                text(&submission.subject),
                text(&submission.message),
            ];
            row.extend(labels.iter().map(|label| extra.get(label).cloned().unwrap_or_default()));
            row.push(
                submission
                    .page_id
                    .and_then(|id| page_titles.get(&id).cloned())
                    .unwrap_or_default(),
            );
            row.push(country(submission).unwrap_or_default());
            row
        })
        .collect();

    let filename = format!("inbox-{}.csv", laravel::now().strftime("%Y-%m-%d"));

    Ok(csv_export::download(&filename, &headers, &rows))
}

fn country(submission: &Submission) -> Option<String> {
    let code = submission.country.as_deref().filter(|code| !code.is_empty())?;

    Some(countries::name(code).map_or_else(|| code.to_owned(), str::to_owned))
}

async fn details(submission: &Submission) -> Vec<Value> {
    let mut rows = Vec::new();

    for (label, kind, value) in [
        ("Email", Some("email"), &submission.email),
        ("Phone", Some("phone"), &submission.phone),
        ("Subject", None, &submission.subject),
    ] {
        if let Some(value) = value.as_deref().filter(|value| !value.is_empty()) {
            rows.push(json!({ "label": t(label).await, "value": value, "kind": kind }));
        }
    }
    for (label, value) in extra_fields(submission).await {
        if !value.is_empty() {
            rows.push(json!({ "label": label, "value": value }));
        }
    }

    rows
}

async fn newsletter_status(submission: &Submission) -> Option<Value> {
    let status = submission.metadata.as_ref()?.get("newsletter")?.as_object()?;
    let service = match status
        .get("provider")
        .and_then(Value::as_str)
        .and_then(newsletter::provider_name)
    {
        Some(name) => name.to_owned(),
        None => t("your list").await,
    };
    let error = status.get("error").and_then(Value::as_str).unwrap_or_default();
    let (color, icon, label, failed) = match status.get("status").and_then(Value::as_str) {
        Some("synced") => ("green", "check", "Added to :service", false),
        Some("failed") => ("red", "x-mark", "Not added to :service", true),
        _ => ("amber", "clock", "Waiting to be added to :service", false),
    };

    Some(json!({
        "color": color,
        "icon": icon,
        "label": t(label).await.replace(":service", &service),
        "error": if color == "green" { "" } else { error },
        "failed": failed,
    }))
}

async fn neighbours(submission: &Submission) -> laravel::Result<(Option<String>, Option<String>)> {
    let (at, id) = (submission.created_at, submission.id);
    let link = |found: Option<Submission>| found.map(|found| format!("{INDEX}/{}", found.id));
    let newer = Submission::query()
        .filter(Submission::created_at.gt(at) | (Submission::created_at.eq(at) & Submission::id.gt(id)))
        .order_by(Submission::created_at.asc())
        .order_by(Submission::id.asc())
        .first()
        .await?;
    let older = Submission::query()
        .filter(Submission::created_at.lt(at) | (Submission::created_at.eq(at) & Submission::id.lt(id)))
        .order_by(Submission::created_at.desc())
        .order_by(Submission::id.desc())
        .first()
        .await?;

    Ok((link(newer), link(older)))
}

pub async fn show(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "inbox.view").await?;
    let mut submission = find(id).await?;
    let mut admin = None;
    if mark_read(&submission, true).await? {
        submission = find(id).await?;
        admin = Some(admin_shell::navigation(&viewer, photo_url(&viewer).await?).await?);
    }

    let page = match submission.page_id {
        Some(page_id) if Page::find(page_id).await?.is_some() => {
            let title = titles::<Page>(&[page_id])
                .await?
                .remove(&page_id)
                .filter(|title| !title.is_empty());
            Some(json!({ "id": page_id, "title": title }))
        }
        _ => None,
    };
    let locale = if localization::is_multilingual().await? {
        submission.locale.as_deref().map(str::to_uppercase)
    } else {
        None
    };

    let (newer, older) = neighbours(&submission).await?;
    let mut page = inertia::render(
        "Inbox/Show",
        props! {
            submission => json!({
                "id": submission.id,
                "name": submission.name.clone().filter(|name| !name.is_empty()),
                "email": submission.email.clone().filter(|email| !email.is_empty()),
                "form_name": submission.form_name.clone().filter(|form| !form.is_empty()),
                "message": submission.message.clone().filter(|message| !message.is_empty()),
                "ip": submission.ip.clone().filter(|ip| !ip.is_empty()),
                "locale": locale,
                "country": country(&submission),
                "page": page,
                "received": viewer_clock::shown(submission.created_at),
                "replied_at": submission.replied_at(),
                "can_reply": submission.r#type != Submission::NEWSLETTER,
                "read_at": submission.read_at.map(|read| read.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()),
            }),
            details => details(&submission).await,
            newsletter => newsletter_status(&submission).await,
            newer => newer,
            older => older,
            can => json!({ "delete": viewer.may("inbox.delete").await? }),
        },
    );
    if let Some(admin) = admin {
        page = page.with("admin", admin);
    }

    Ok(page)
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<i64>, request: Request) -> laravel::Result<Redirect> {
    authorize(&auth, "inbox.delete").await?;

    if let Some(submission) = Submission::find(id).await? {
        delete(submission).await?;
    }

    let from_message = request.header("referer").is_some_and(|referer| {
        referer
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .ends_with(&format!("{INDEX}/{id}"))
    });
    let redirect = if from_message {
        Redirect::to(INDEX)
    } else {
        Redirect::back()
    };

    Ok(redirect.with("toast", toast(t(DELETED).await, "success", None)))
}

pub async fn retry_newsletter(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "inbox.view").await?;
    let submission = find(id).await?;

    if submission.newsletter_status() != Some("failed") {
        return Ok(Redirect::back());
    }

    let settings = SiteSettings::current().await?;
    let Some(provider) = newsletter::provider(&settings) else {
        return Ok(Redirect::back().with(
            "toast",
            toast(t("Connect a newsletter service first.").await, "warning", None),
        ));
    };

    submissions::mark_newsletter(&submission, provider, "pending", None).await?;
    queue::dispatch(SubscribeToNewsletter {
        submission_id: submission.id,
    })
    .await?;

    Ok(Redirect::back().with("toast", toast(t("Sent again.").await, "success", None)))
}
