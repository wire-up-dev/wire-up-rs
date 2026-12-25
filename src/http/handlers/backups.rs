use laravel::auth::Auth;
use laravel::http::{Download, File};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest, invalid};
use serde_json::{Value, json};

use crate::http::handlers::app_integrations::{allows_another_test, last_four, report};
use crate::http::handlers::users::{authorize, toast};
use crate::jobs::{CopyBackupOffsite, RunBackup};
use crate::localization::t;
use crate::models::User;
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::offsite_backups::{self, Connection};
use crate::services::settings;
use crate::services::site_settings::SiteSettings;
use crate::services::{backups, system_health};

#[laravel::input]
#[validate(anyone)]
pub struct BackupSettings {
    #[serde(default)]
    enabled: bool,
    frequency: Option<String>,
    keep: Option<Value>,
    #[serde(default)]
    include_files: bool,
}

pub async fn show(auth: Auth<User>) -> laravel::Result<Page> {
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;

    Ok(inertia::render(
        "Settings/Backups",
        props! {
            can_edit => viewer.may("settings.edit").await?,
            settings => json!({
                "enabled": backups::enabled(&settings),
                "frequency": backups::frequency(&settings),
                "keep": backups::to_keep(&settings),
                "include_files": backups::includes_files(&settings),
            }),
            state => serde_json::to_value(backups::state().await)?,
            scheduler_running => system_health::scheduler_is_running().await?,
            developer => viewer.is_developer().await?,
            backups => inertia::defer(listing).group("files"),
            disk => inertia::defer(disk).group("files"),
            offsite => offsite_props(&settings),
            offsite_state => offsite_backups::state().await,
            offsite_files => inertia::defer(offsite_files).group("offsite"),
        },
    ))
}

async fn listing() -> laravel::Result<Value> {
    Ok(serde_json::to_value(backups::all())?)
}

async fn offsite_files() -> laravel::Result<Value> {
    let settings = SiteSettings::current().await?;

    Ok(serde_json::to_value(
        offsite_backups::files(&Connection::saved(&settings)).await,
    )?)
}

fn site_host() -> String {
    let url = laravel::config().app.url.clone();
    let rest = url.split_once("://").map_or(url.as_str(), |(_, rest)| rest);

    rest.split(['/', ':', '?', '#']).next().unwrap_or_default().to_owned()
}

fn offsite_props(settings: &SiteSettings) -> Value {
    let connection = Connection::saved(settings);

    json!({
        "connected": connection.connected(),
        "location": connection.location(),
        "hint": last_four(&connection.secret_key),
        "keep": settings.offsite_backups_to_keep(),
        "form": {
            "endpoint": connection.endpoint,
            "region": if connection.region.is_empty() { "auto".to_owned() } else { connection.region.clone() },
            "bucket": connection.bucket,
            "folder": if settings.string("offsite_folder").trim().is_empty() { site_host() } else { connection.folder.clone() },
            "access_key": connection.access_key,
        },
    })
}

async fn disk() -> laravel::Result<Value> {
    Ok(json!({ "used": backups::total_bytes(), "free": backups::free_bytes().await }))
}

pub async fn update(auth: Auth<User>, form: ValidRequest<BackupSettings>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let frequency = form.frequency.as_deref().unwrap_or_default();
    if !["daily", "weekly"].contains(&frequency) {
        invalid!(frequency => t("Choose daily or weekly.").await);
    }
    let keep = match &form.keep {
        Some(Value::Number(number)) => number.as_i64(),
        Some(Value::String(text)) => text.trim().parse::<i64>().ok(),
        _ => None,
    };
    let Some(keep) = keep.filter(|keep| (1..=30).contains(keep)) else {
        invalid!(keep => t("Keep between 1 and 30 backups.").await);
    };

    settings::update([
        ("backups_enabled".to_owned(), json!(form.enabled)),
        ("backup_frequency".to_owned(), json!(frequency)),
        ("backups_to_keep".to_owned(), json!(keep)),
        ("backup_include_files".to_owned(), json!(form.include_files)),
    ])
    .await?;

    Ok(Redirect::back().with("toast", toast(t("Backup settings saved.").await, "success", None)))
}

pub async fn start(auth: Auth<User>) -> laravel::Result<Redirect> {
    let user = authorize(&auth, "settings.edit").await?;

    if backups::running().await {
        return Ok(Redirect::back().with("toast", toast(t("A backup is already running.").await, "warning", None)));
    }

    backups::mark_pending().await?;
    RunBackup { user_id: Some(user.id) }.dispatch().await?;

    Ok(Redirect::back())
}

pub async fn dismiss(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    backups::clear_state().await?;

    Ok(Redirect::back())
}

pub async fn download(auth: Auth<User>, Params(file): Params<String>) -> laravel::Result<File> {
    authorize(&auth, "settings.edit").await?;

    let path = backups::find(&file).ok_or_else(|| laravel::abort(404))?;

    Ok(File::download(path).name(file))
}

pub async fn destroy(auth: Auth<User>, Params(file): Params<String>) -> laravel::Result<Redirect> {
    let user = authorize(&auth, "settings.edit").await?;

    if !backups::delete(&file) {
        return Ok(Redirect::back().with(
            "toast",
            toast(t("That backup could not be deleted.").await, "danger", None),
        ));
    }

    entry(ActivityEvent::BackupDeleted)
        .label(&file)
        .by(Some(user.id))
        .record()
        .await;

    Ok(Redirect::back().with("toast", toast(t("Backup deleted.").await, "success", None)))
}

#[laravel::input]
#[validate(anyone)]
pub struct OffsiteForm {
    #[serde(default)]
    enabled: bool,
    endpoint: Option<String>,
    region: Option<String>,
    bucket: Option<String>,
    folder: Option<String>,
    access_key: Option<String>,
    secret_key: Option<String>,
    keep: Option<Value>,
}

fn typed(value: Option<&String>) -> String {
    value.map(|text| text.trim().to_owned()).unwrap_or_default()
}

fn is_endpoint(endpoint: &str) -> bool {
    let rest = endpoint
        .strip_prefix("https://")
        .or_else(|| endpoint.strip_prefix("http://"));

    rest.is_some_and(|rest| {
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();

        !host.is_empty()
            && !rest.chars().any(char::is_whitespace)
            && host
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | ':' | '[' | ']'))
    })
}

async fn validated_connection(form: &OffsiteForm, settings: &SiteSettings) -> Result<Connection, InvalidInput> {
    let saved = Connection::saved(settings);
    let endpoint = typed(form.endpoint.as_ref()).trim_end_matches('/').to_owned();
    let region = typed(form.region.as_ref());
    let bucket = typed(form.bucket.as_ref());
    let folder = typed(form.folder.as_ref()).trim_matches('/').to_owned();
    let access_key = typed(form.access_key.as_ref());
    let secret_key = typed(form.secret_key.as_ref());
    let secret_key = if secret_key.is_empty() {
        saved.secret_key
    } else {
        secret_key
    };
    let mut errors = InvalidInput::new();

    if !endpoint.is_empty() && (endpoint.chars().count() > 255 || !is_endpoint(&endpoint)) {
        errors.add(
            "endpoint",
            t("Enter the endpoint as a full address, like https://example.r2.cloudflarestorage.com.").await,
        );
    }
    if region.chars().count() > 50
        || !region
            .chars()
            .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
    {
        errors.add(
            "region",
            t("Enter the region exactly as your storage provider shows it, like auto or us-east-1.").await,
        );
    }
    if bucket.is_empty() {
        errors.add("bucket", t("Enter the bucket name.").await);
    } else if bucket.chars().count() > 255
        || !bucket
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-'))
    {
        errors.add(
            "bucket",
            t("Enter the bucket name exactly as your storage provider shows it.").await,
        );
    }
    if folder.chars().count() > 255
        || folder.contains("..")
        || !folder
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-' | '/'))
    {
        errors.add(
            "folder",
            t("Use only letters, numbers, dots, dashes and slashes in the folder.").await,
        );
    }
    if access_key.is_empty() {
        errors.add("access_key", t("Enter the access key ID.").await);
    } else if access_key.chars().count() > 255 {
        errors.add("access_key", t("The access key ID is too long.").await);
    }
    if secret_key.is_empty() {
        errors.add("secret_key", t("Enter the secret access key.").await);
    } else if secret_key.chars().count() > 255 {
        errors.add("secret_key", t("The secret access key is too long.").await);
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    Ok(Connection {
        endpoint,
        region: if region.is_empty() { "auto".to_owned() } else { region },
        bucket,
        folder,
        access_key,
        secret_key,
    })
}

const OFFSITE_KEYS: [&str; 6] = [
    "offsite_endpoint",
    "offsite_region",
    "offsite_bucket",
    "offsite_folder",
    "offsite_access_key",
    "offsite_secret_key",
];

pub async fn update_offsite(auth: Auth<User>, form: ValidRequest<OffsiteForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let settings = SiteSettings::current().await?;

    if !form.enabled {
        settings::update(OFFSITE_KEYS.map(|key| (key.to_owned(), json!("")))).await?;

        return Ok(Redirect::back().with("toast", toast(t("Off-site copies are off.").await, "success", None)));
    }

    let validated = validated_connection(&form, &settings).await;
    let mut errors = validated.clone().err().unwrap_or_else(InvalidInput::new);
    let keep = match &form.keep {
        Some(Value::Number(number)) => number.as_i64(),
        Some(Value::String(text)) => text.trim().parse::<i64>().ok(),
        _ => None,
    }
    .filter(|keep| (1..=100).contains(keep));

    if keep.is_none() {
        errors.add("keep", t("Keep between 1 and 100 copies.").await);
    }
    let (Ok(connection), Some(keep), true) = (validated, keep, errors.is_empty()) else {
        return Err(errors.into());
    };

    settings::update([
        ("offsite_endpoint".to_owned(), json!(connection.endpoint)),
        ("offsite_region".to_owned(), json!(connection.region)),
        ("offsite_bucket".to_owned(), json!(connection.bucket)),
        ("offsite_folder".to_owned(), json!(connection.folder)),
        ("offsite_access_key".to_owned(), json!(connection.access_key)),
        ("offsite_secret_key".to_owned(), json!(connection.secret_key)),
        ("offsite_backups_to_keep".to_owned(), json!(keep)),
    ])
    .await?;

    Ok(Redirect::back().with("toast", toast(t("Off-site copies saved.").await, "success", None)))
}

pub async fn test_offsite(auth: Auth<User>, form: ValidRequest<OffsiteForm>) -> laravel::Result<Redirect> {
    let user = authorize(&auth, "settings.edit").await?;
    let settings = SiteSettings::current().await?;
    let connection = validated_connection(&form, &settings)
        .await
        .map_err(laravel::Error::from)?;

    if let Some(redirect) = allows_another_test(&user).await? {
        return Ok(redirect);
    }

    Ok(report(offsite_backups::test(&connection).await))
}

pub async fn retry_offsite(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let state = offsite_backups::state().await.unwrap_or_default();
    if state["status"] == "copying" {
        return Ok(Redirect::back());
    }
    let Some(file) = state.get("file").and_then(Value::as_str).map(str::to_owned) else {
        return Ok(Redirect::back());
    };

    offsite_backups::mark_copying(&file).await?;
    CopyBackupOffsite { file }.dispatch().await?;

    Ok(Redirect::back())
}

pub async fn dismiss_offsite(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    offsite_backups::clear_state().await?;

    Ok(Redirect::back())
}

pub async fn download_offsite(auth: Auth<User>, Params(file): Params<String>) -> laravel::Result<Download> {
    authorize(&auth, "settings.edit").await?;

    let connection = Connection::saved(&SiteSettings::current().await?);

    if !connection.connected() {
        return Err(laravel::abort(404));
    }

    let read = offsite_backups::read(&connection, &file)
        .await
        .map_err(|_| laravel::abort(404))?;

    Ok(Download::try_stream(file, read.stream))
}
