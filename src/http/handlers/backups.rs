use laravel::auth::Auth;
use laravel::http::File;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::jobs::RunBackup;
use crate::localization::t;
use crate::models::User;
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::backups;
use crate::services::settings;
use crate::services::site_settings::SiteSettings;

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
            backups => inertia::defer(listing).group("files"),
            disk => inertia::defer(disk).group("files"),
        },
    ))
}

async fn listing() -> laravel::Result<Value> {
    Ok(serde_json::to_value(backups::all())?)
}

async fn disk() -> laravel::Result<Value> {
    Ok(json!({ "used": backups::total_bytes(), "free": backups::free_bytes() }))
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
