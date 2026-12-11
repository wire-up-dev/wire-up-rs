use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Map, Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::localization::{self, t, t_with};
use crate::models::{Media, User};
use crate::services::content_editor::{LocaleQuery, editor_locales, requested_or_current_locale};
use crate::services::editor_media;
use crate::services::settings;
use crate::services::site_settings::SiteSettings;

#[laravel::input]
#[validate(anyone)]
pub struct IdentitySettings {
    #[serde(default)]
    title: Map<String, Value>,
    #[serde(default)]
    description: Map<String, Value>,
    favicon: Option<Value>,
    default_og_image: Option<Value>,
    #[serde(default)]
    noindex: bool,
}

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

async fn stored_image(
    errors: &mut InvalidInput,
    field: &str,
    missing: &str,
    input: Option<&Value>,
) -> laravel::Result<Value> {
    let Some(id) = input.and_then(|input| input.get("id")).and_then(Value::as_i64) else {
        return Ok(Value::Null);
    };

    if Media::find(id).await?.filter(|media| media.r#type == "image").is_none() {
        errors.add(field, t(missing).await);

        return Ok(Value::Null);
    }

    editor_media::stored_background(input.unwrap_or(&Value::Null)).await
}

fn text(map: &Map<String, Value>, code: &str) -> String {
    map.get(code)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

pub async fn update(auth: Auth<User>, form: ValidRequest<IdentitySettings>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let codes = localization::active_locale_codes().await?;
    let mut errors = InvalidInput::new();
    let mut titles = Map::new();
    let mut descriptions = Map::new();

    for code in &codes {
        let title = text(&form.title, code);
        let description = text(&form.description, code);
        let field = format!("title.{code}");

        if title.is_empty() {
            errors.add(&field, t("Enter a title for the selected language.").await);
        } else if title.chars().count() < 3 {
            errors.add(
                &field,
                t_with("The title must be at least :min characters.", &[("min", "3")]).await,
            );
        } else if title.chars().count() > 120 {
            errors.add(
                &field,
                t_with("The title may not exceed :max characters.", &[("max", "120")]).await,
            );
        }

        if description.chars().count() > 255 {
            errors.add(
                format!("description.{code}"),
                t_with("The tagline may not exceed :max characters.", &[("max", "255")]).await,
            );
        }

        titles.insert(code.clone(), Value::from(title));

        if !description.is_empty() {
            descriptions.insert(code.clone(), Value::from(description));
        }
    }

    let favicon = stored_image(
        &mut errors,
        "favicon",
        "The selected favicon is no longer available.",
        form.favicon.as_ref(),
    )
    .await?;
    let share_image = stored_image(
        &mut errors,
        "default_og_image",
        "The selected share image is no longer available.",
        form.default_og_image.as_ref(),
    )
    .await?;

    if !errors.is_empty() {
        return Err(errors.into());
    }

    settings::update([
        ("title".to_owned(), Value::Object(titles)),
        ("description".to_owned(), Value::Object(descriptions)),
        ("favicon".to_owned(), favicon),
        ("default_og_image".to_owned(), share_image),
        ("noindex".to_owned(), json!(form.noindex)),
    ])
    .await?;

    Ok(Redirect::back().with("toast", toast(t("Identity has been updated.").await, "success", None)))
}
