use std::collections::{BTreeMap, BTreeSet};

use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Map, Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::localization::{self, OLDER_ACCEPTED, OLDER_REQUIRED};
use crate::models::User;
use crate::services::site_settings::SiteSettings;
use crate::services::{date_names, settings, ui_strings};

#[laravel::input]
#[validate(anyone)]
pub struct TranslationString {
    locale: Option<String>,
    string: Option<String>,
    value: Option<String>,
}

async fn interface_locales() -> Vec<(String, String)> {
    let default = localization::default_locale();
    let mut locales: Vec<(String, String)> = localization::active_locales()
        .await
        .iter()
        .map(|active| (active.code.clone(), active.name.clone()))
        .collect();

    locales.sort_by_key(|(code, _)| *code == default);

    locales
}

fn stored(settings: &SiteSettings, locale: &str, strings: &BTreeSet<String>) -> Map<String, Value> {
    settings
        .get("ui_translations")
        .and_then(|translations| translations.get(locale))
        .and_then(Value::as_object)
        .map(|lines| {
            lines
                .iter()
                .filter_map(|(string, value)| {
                    let line = value.as_str().unwrap_or_default().trim();
                    (strings.contains(string) && !line.is_empty()).then(|| (string.clone(), Value::from(line)))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub async fn edit(auth: Auth<User>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;
    let strings: BTreeSet<String> = ui_strings::strings().into_iter().collect();
    let locales = interface_locales().await;
    let translations: Map<String, Value> = locales
        .iter()
        .map(|(code, _)| (code.clone(), Value::Object(stored(&settings, code, &strings))))
        .collect();

    Ok(inertia::render(
        "Settings/Translations",
        props! {
            catalog => ui_strings::catalog(),
            locales => locales
                .iter()
                .map(|(code, name)| json!({ "code": code, "name": name }))
                .collect::<Vec<_>>(),
            translations => translations,
            built_in => locales
                .iter()
                .map(|(code, _)| (code.as_str(), date_names::built_in(code)))
                .collect::<BTreeMap<_, _>>(),
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

pub async fn update(auth: Auth<User>, form: ValidRequest<TranslationString>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let strings: BTreeSet<String> = ui_strings::strings().into_iter().collect();
    let locales = interface_locales().await;
    let (locale, string) = (
        form.locale.clone().unwrap_or_default(),
        form.string.clone().unwrap_or_default(),
    );

    if !strings.contains(&string) || !locales.iter().any(|(code, _)| *code == locale) {
        return Ok(Redirect::back());
    }

    let settings = SiteSettings::current().await?;
    let mut kept = strings;
    kept.extend([OLDER_ACCEPTED.to_owned(), OLDER_REQUIRED.to_owned()]);
    let mut clean = Map::new();

    for (code, _) in &locales {
        let mut lines = stored(&settings, code, &kept);

        if *code == locale {
            let value = form.value.as_deref().unwrap_or_default().trim();

            if value.is_empty() {
                lines.remove(&string);
            } else {
                lines.insert(string.clone(), Value::from(value));
            }
        }

        if !lines.is_empty() {
            clean.insert(code.clone(), Value::Object(lines));
        }
    }

    settings::update([("ui_translations".to_owned(), Value::Object(clean))]).await?;

    Ok(Redirect::back().with(
        "toast",
        toast(localization::t("Translation saved.").await, "success", None),
    ))
}
