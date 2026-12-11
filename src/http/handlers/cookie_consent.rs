use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Map, Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::localization::{self, t, t_with, translate, ui_lines};
use crate::models::User;
use crate::models::behaviours::strip_tags;
use crate::services::content_editor::{LocaleQuery, editor_locales, requested_or_current_locale};
use crate::services::site_settings::SiteSettings;
use crate::services::{block_html_sanitizer, settings};

const DEFAULT_MESSAGE: &str = "We use cookies to understand how visitors use this site.";

const LABELS: [(&str, &str, &str); 3] = [
    ("accept", "Accept", "The Accept button may not exceed :max characters."),
    (
        "decline",
        "Decline",
        "The Decline button may not exceed :max characters.",
    ),
    (
        "link",
        "Cookie settings",
        "The footer link may not exceed :max characters.",
    ),
];

#[laravel::input]
#[validate(anyone)]
pub struct CookieConsentSettings {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    message: Map<String, Value>,
    #[serde(default)]
    accept: Map<String, Value>,
    #[serde(default)]
    decline: Map<String, Value>,
    #[serde(default)]
    link: Map<String, Value>,
}

fn filled(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !strip_tags(text).trim().is_empty())
        .map(str::to_owned)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub async fn edit(auth: Auth<User>, Query(query): Query<LocaleQuery>) -> laravel::Result<InertiaPage> {
    let language_options = editor_locales().await?;
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;
    let codes = localization::active_locale_codes().await?;
    let mut fields: Map<String, Value> = Map::new();

    for field in ["message", "accept", "decline", "link"] {
        let saved = settings
            .get(&format!("cookie_consent_{field}"))
            .and_then(Value::as_object);
        let mut values = Map::new();

        for code in &codes {
            let lines = ui_lines(code).await;
            let text = match filled(saved.and_then(|saved| saved.get(code))) {
                Some(text) => text,
                None if field == "message" => format!("<p>{}</p>", escape(&translate(&lines, DEFAULT_MESSAGE, &[]))),
                None => {
                    let default = LABELS
                        .iter()
                        .find(|(key, _, _)| *key == field)
                        .map_or("", |(_, text, _)| *text);
                    translate(&lines, default, &[])
                }
            };
            values.insert(code.clone(), Value::from(text));
        }

        fields.insert(field.to_owned(), Value::Object(values));
    }

    fields.insert("enabled".to_owned(), json!(settings.cookie_consent_enabled()));

    Ok(inertia::render(
        "Settings/CookieConsent",
        props! {
            form => Value::Object(fields),
            locale => requested_or_current_locale(&query.locale, &language_options),
            locales => language_options,
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

pub async fn update(auth: Auth<User>, form: ValidRequest<CookieConsentSettings>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let codes = localization::active_locale_codes().await?;
    let mut errors = InvalidInput::new();
    let mut messages = Map::new();
    let mut labels: [Map<String, Value>; 3] = Default::default();

    for code in &codes {
        let message = form.message.get(code).and_then(Value::as_str).unwrap_or_default();

        if message.chars().count() > 1000 {
            errors.add(
                format!("message.{code}"),
                t_with("The message may not exceed :max characters.", &[("max", "1000")]).await,
            );
        } else if let Some(clean) = filled(Some(&Value::from(block_html_sanitizer::value(message.trim())))) {
            messages.insert(code.clone(), Value::from(clean));
        }

        for (index, (field, _, too_long)) in LABELS.iter().enumerate() {
            let input = match *field {
                "accept" => &form.accept,
                "decline" => &form.decline,
                _ => &form.link,
            };
            let Some(text) = filled(input.get(code)) else {
                continue;
            };

            if text.chars().count() > 40 {
                errors.add(format!("{field}.{code}"), t_with(too_long, &[("max", "40")]).await);
            } else {
                labels[index].insert(code.clone(), Value::from(text));
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    let [accept, decline, link] = labels;

    settings::update([
        ("cookie_consent_enabled".to_owned(), json!(form.enabled)),
        ("cookie_consent_message".to_owned(), Value::Object(messages)),
        ("cookie_consent_accept".to_owned(), Value::Object(accept)),
        ("cookie_consent_decline".to_owned(), Value::Object(decline)),
        ("cookie_consent_link".to_owned(), Value::Object(link)),
    ])
    .await?;

    Ok(Redirect::back().with(
        "toast",
        toast(t("Cookie consent has been updated.").await, "success", None),
    ))
}
