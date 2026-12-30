use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::localization::{self, t, t_with};
use crate::services::site_settings::SiteSettings;
use crate::services::text_slug;
use crate::services::{editor_media, settings};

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

#[derive(Clone, Debug, Default)]
pub struct IdentityChanges {
    pub title: Option<Map<String, Value>>,
    pub description: Option<Map<String, Value>>,
    pub favicon: Option<Value>,
    pub default_og_image: Option<Value>,
    pub noindex: Option<bool>,
}

fn text(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().trim().to_owned()
}

async fn check_title(errors: &mut InvalidInput, code: &str, title: &str) {
    let field = format!("title.{code}");

    if title.is_empty() {
        errors.add(&field, t("Enter a title for the selected language.").await);
    } else if text_slug::is_short_title(title) {
        errors.add(&field, t_with("Use at least :min characters.", &[("min", "3")]).await);
    } else if title.chars().count() > 120 {
        errors.add(&field, t_with("Use :max characters or fewer.", &[("max", "120")]).await);
    }
}

async fn checked(changes: &IdentityChanges) -> laravel::Result<Vec<(String, Value)>> {
    let mut errors = InvalidInput::new();
    let mut values = Vec::new();

    if let Some(titles) = &changes.title {
        let mut clean = Map::new();
        for (code, title) in titles {
            let title = text(Some(title));
            check_title(&mut errors, code, &title).await;
            clean.insert(code.clone(), Value::from(title));
        }
        values.push(("title".to_owned(), Value::Object(clean)));
    }

    if let Some(descriptions) = &changes.description {
        let mut clean = Map::new();
        for (code, description) in descriptions {
            let description = text(Some(description));
            if description.chars().count() > 255 {
                errors.add(
                    format!("description.{code}"),
                    t_with("Use :max characters or fewer.", &[("max", "255")]).await,
                );
            }
            clean.insert(code.clone(), Value::from(description));
        }
        values.push(("description".to_owned(), Value::Object(clean)));
    }

    for (field, missing, image) in [
        (
            "favicon",
            "The selected favicon is no longer available.",
            &changes.favicon,
        ),
        (
            "default_og_image",
            "The selected share image is no longer available.",
            &changes.default_og_image,
        ),
    ] {
        if image.is_some() {
            let stored = editor_media::checked_image(&mut errors, field, missing, image.as_ref()).await?;
            values.push((field.to_owned(), stored));
        }
    }

    if let Some(noindex) = changes.noindex {
        values.push(("noindex".to_owned(), json!(noindex)));
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(values)
}

async fn store(mut values: Vec<(String, Value)>) -> laravel::Result<Vec<String>> {
    for (key, value) in &mut values {
        if key == "description"
            && let Value::Object(descriptions) = value
        {
            descriptions.retain(|_, description| description != "");
        }
    }

    settings::update(values).await
}

pub async fn save(form: &IdentitySettings) -> laravel::Result<Vec<String>> {
    let codes = localization::active_locale_codes().await?;
    let every_language = |texts: &Map<String, Value>| {
        codes
            .iter()
            .map(|code| (code.clone(), texts.get(code).cloned().unwrap_or(Value::Null)))
            .collect()
    };

    store(
        checked(&IdentityChanges {
            title: Some(every_language(&form.title)),
            description: Some(every_language(&form.description)),
            favicon: Some(form.favicon.clone().unwrap_or(Value::Null)),
            default_og_image: Some(form.default_og_image.clone().unwrap_or(Value::Null)),
            noindex: Some(form.noindex),
        })
        .await?,
    )
    .await
}

pub async fn change(changes: &IdentityChanges) -> laravel::Result<Vec<String>> {
    let mut values = checked(changes).await?;
    let settings = SiteSettings::current().await?;

    for (key, value) in &mut values {
        if ["title", "description"].contains(&key.as_str())
            && let Value::Object(given) = value
        {
            let mut merged = settings
                .get(key)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            merged.append(given);
            *given = merged;
        }
    }

    store(values).await
}
