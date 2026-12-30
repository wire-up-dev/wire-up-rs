use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::localization::{t, t_with};
use crate::services::field_errors::is_web_url;
use crate::services::settings;
use crate::services::site_settings::{SOCIAL_ICON_VARIANTS, SiteSettings};

pub const PLATFORMS: [(&str, &str, &str); 7] = [
    ("facebook", "Facebook URL", "https://facebook.com/yourpage"),
    ("linkedin", "LinkedIn URL", "https://linkedin.com/company/yourcompany"),
    ("github", "GitHub URL", "https://github.com/yourorg"),
    ("x", "X (Twitter) URL", "https://x.com/yourhandle"),
    ("youtube", "YouTube URL", "https://youtube.com/@yourchannel"),
    ("instagram", "Instagram URL", "https://instagram.com/yourhandle"),
    ("tiktok", "TikTok URL", "https://tiktok.com/@yourhandle"),
];

async fn checked(errors: &mut InvalidInput, links: &Map<String, Value>) -> Map<String, Value> {
    let mut clean = Map::new();

    for (key, name, _) in PLATFORMS {
        let url = links.get(key).and_then(Value::as_str).unwrap_or_default().trim();

        if url.is_empty() {
            continue;
        }

        if url.len() > 255 || !is_web_url(url) {
            errors.add(
                format!("links.{key}"),
                t_with("Enter a valid :platform.", &[("platform", name)]).await,
            );
        }

        clean.insert(key.to_owned(), Value::from(url));
    }

    clean
}

pub async fn save(links: &Map<String, Value>, variant: &str) -> laravel::Result<Vec<String>> {
    let mut errors = InvalidInput::new();
    let links = checked(&mut errors, links).await;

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
    .await
}

pub async fn change(links: &Map<String, Value>) -> laravel::Result<Vec<String>> {
    let mut errors = InvalidInput::new();
    let mut given = checked(&mut errors, links).await;

    if !errors.is_empty() {
        return Err(errors.into());
    }

    let settings = SiteSettings::current().await?;
    let mut merged = settings
        .get("social")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    merged.retain(|key, _| !links.contains_key(key));
    merged.append(&mut given);

    settings::update([("social".to_owned(), Value::Object(merged))]).await
}
