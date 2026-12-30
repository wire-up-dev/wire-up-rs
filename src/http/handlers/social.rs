use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Map, Value, json};

use crate::http::handlers::users::{authorize, settings_saved};
use crate::localization::t;
use crate::models::User;
use crate::services::site_settings::{SOCIAL_PLATFORMS, SiteSettings};
use crate::services::social_links::{self, PLATFORMS};

#[laravel::input]
#[validate(anyone)]
pub struct SocialSettings {
    #[serde(default)]
    links: Map<String, Value>,
    variant: Option<String>,
}

pub async fn edit(auth: Auth<User>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;
    let saved: Map<String, Value> = settings
        .social_links()
        .into_iter()
        .map(|(key, url)| (key.to_owned(), Value::from(url)))
        .collect();
    let mut platforms = Vec::new();

    for (key, name, placeholder) in PLATFORMS {
        platforms.push(json!({
            "key": key,
            "label": t(name).await,
            "placeholder": placeholder,
        }));
    }

    let links: Map<String, Value> = SOCIAL_PLATFORMS
        .iter()
        .map(|key| {
            (
                (*key).to_owned(),
                saved.get(*key).cloned().unwrap_or_else(|| Value::from("")),
            )
        })
        .collect();

    Ok(inertia::render(
        "Settings/Social",
        props! {
            form => json!({ "links": links, "variant": settings.social_icon_variant() }),
            platforms => platforms,
            variants => vec![
                json!({ "value": "solid", "label": t("Solid").await }),
                json!({ "value": "outline", "label": t("Outline").await }),
            ],
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

pub async fn update(auth: Auth<User>, form: ValidRequest<SocialSettings>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    social_links::save(&form.links, form.variant.as_deref().unwrap_or_default()).await?;

    Ok(settings_saved().await)
}
