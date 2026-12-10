use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Map, Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::localization::{t, t_with};
use crate::models::User;
use crate::services::settings;
use crate::services::site_settings::{SOCIAL_ICON_VARIANTS, SOCIAL_PLATFORMS, SiteSettings};

const PLATFORMS: [(&str, &str, &str); 7] = [
    ("facebook", "Facebook URL", "https://facebook.com/yourpage"),
    ("linkedin", "LinkedIn URL", "https://linkedin.com/company/yourcompany"),
    ("github", "GitHub URL", "https://github.com/yourorg"),
    ("x", "X (Twitter) URL", "https://x.com/yourhandle"),
    ("youtube", "YouTube URL", "https://youtube.com/@yourchannel"),
    ("instagram", "Instagram URL", "https://instagram.com/yourhandle"),
    ("tiktok", "TikTok URL", "https://tiktok.com/@yourhandle"),
];

#[laravel::input]
#[validate(anyone)]
pub struct SocialSettings {
    #[serde(default)]
    links: Map<String, Value>,
    variant: Option<String>,
}

fn is_web_url(value: &str) -> bool {
    let Some((scheme, rest)) = value.split_once("://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();

    ["http", "https"].contains(&scheme.to_ascii_lowercase().as_str())
        && !host.is_empty()
        && !value.chars().any(char::is_whitespace)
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

    let mut errors = InvalidInput::new();
    let mut links = Map::new();
    let variant = form.variant.as_deref().unwrap_or_default();

    for (key, name, _) in PLATFORMS {
        let url = form.links.get(key).and_then(Value::as_str).unwrap_or_default().trim();

        if url.is_empty() {
            continue;
        }

        if url.len() > 255 || !is_web_url(url) {
            errors.add(
                format!("links.{key}"),
                t_with("Enter a valid :platform.", &[("platform", name)]).await,
            );
        }

        links.insert(key.to_owned(), Value::from(url));
    }

    if !SOCIAL_ICON_VARIANTS.contains(&variant) {
        errors.add("variant", t("Select an icon style.").await);
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    settings::update([
        ("social".to_owned(), Value::Object(links)),
        ("social_icon_variant".to_owned(), json!(variant)),
    ])
    .await?;

    Ok(Redirect::back().with(
        "toast",
        toast(t("Social links have been updated.").await, "success", None),
    ))
}
