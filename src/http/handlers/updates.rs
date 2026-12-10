use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::http::handlers::users::{authorize, toast};
use crate::localization::t;
use crate::models::User;
use crate::services::settings;
use crate::services::site_settings::SiteSettings;
use crate::services::updates;

#[laravel::input]
#[validate(anyone)]
pub struct AutoUpdate {
    #[serde(default)]
    enabled: bool,
}

pub async fn show(auth: Auth<User>) -> laravel::Result<Page> {
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;
    let latest = updates::cached().await;
    let available = updates::available().await;

    Ok(inertia::render(
        "Settings/Updates",
        props! {
            can_edit => viewer.may("settings.edit").await?,
            current => updates::current_version(),
            available => available.clone(),
            notes => if available.is_some() { latest.notes } else { Vec::new() },
            checked_at => latest.checked_at.map(|at| at.to_string()),
            held_back => latest.held_back,
            auto_update => settings.flag("auto_update", false),
            state => serde_json::to_value(updates::state().await)?,
        },
    ))
}

pub async fn check(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let message = if updates::check().await.failed {
        toast(
            t("Couldn’t reach the release server. Check that this server can connect to GitHub.").await,
            "danger",
            None,
        )
    } else {
        toast(t("Checked for updates.").await, "success", None)
    };

    Ok(Redirect::back().with("toast", message))
}

pub async fn start(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let Some(available) = updates::available().await else {
        return Ok(Redirect::back());
    };

    if !updates::may_start().await {
        return Ok(Redirect::back().with(
            "toast",
            toast(t("An update is already running.").await, "warning", None),
        ));
    }

    updates::queue_update(&available).await?;

    Ok(Redirect::back())
}

pub async fn dismiss(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    updates::clear_state().await?;

    Ok(Redirect::back())
}

pub async fn auto_update(auth: Auth<User>, form: ValidRequest<AutoUpdate>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    settings::update([("auto_update".to_owned(), json!(form.enabled))]).await?;

    let message = if form.enabled {
        t("Automatic updates are on.").await
    } else {
        t("Automatic updates are off.").await
    };

    Ok(Redirect::back().with("toast", toast(message, "success", None)))
}
