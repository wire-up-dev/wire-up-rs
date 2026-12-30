use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Map, Value, json};

use crate::http::handlers::users::{authorize, settings_saved};
use crate::localization;
use crate::models::User;
use crate::services::content_editor::{LocaleQuery, editor_locales, requested_or_current_locale};
use crate::services::editor_media;
use crate::services::site_identity::{self, IdentitySettings};
use crate::services::site_settings::SiteSettings;

fn locale_map(settings: &SiteSettings, key: &str, locales: &[String]) -> Map<String, Value> {
    let saved = settings.get(key).and_then(Value::as_object);

    locales
        .iter()
        .map(|code| {
            let text = saved
                .and_then(|saved| saved.get(code))
                .and_then(Value::as_str)
                .unwrap_or_default();
            (code.clone(), Value::from(text))
        })
        .collect()
}

pub async fn edit(auth: Auth<User>, Query(query): Query<LocaleQuery>) -> laravel::Result<InertiaPage> {
    let language_options = editor_locales().await?;
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;
    let codes = localization::active_locale_codes().await?;
    let app_url = laravel::config().app.url.trim_end_matches('/').to_owned();
    let host = app_url
        .split_once("://")
        .map_or(app_url.as_str(), |(_, host)| host)
        .to_owned();

    Ok(inertia::render(
        "Settings/Identity",
        props! {
            form => json!({
                "title": locale_map(&settings, "title", &codes),
                "description": locale_map(&settings, "description", &codes),
                "favicon": editor_media::editor_background(settings.get("favicon")).await?,
                "default_og_image": editor_media::editor_background(settings.get("default_og_image")).await?,
                "noindex": settings.noindex(),
            }),
            locale => requested_or_current_locale(&query.locale, &language_options),
            locales => language_options,
            host => host,
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

pub async fn update(auth: Auth<User>, form: ValidRequest<IdentitySettings>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    site_identity::save(&form).await?;

    Ok(settings_saved().await)
}
