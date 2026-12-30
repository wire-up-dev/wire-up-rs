use std::collections::BTreeMap;
use std::sync::Arc;

use laravel::time::ToSpan;
use laravel::view::minijinja::value::{Kwargs, Value as TemplateValue};
use laravel::view::minijinja::{Error as TemplateError, State};
use laravel::{cache, context};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::Locale;
use crate::services::site_settings::SiteSettings;

const LOCALE_KEY: &str = "locale";
const LOCALES_CACHE_KEY: &str = "site-locales";
const LOCALES_VERSION_KEY: &str = "localization.version";
pub const UI_STRINGS_VIEW_KEY: &str = "ui_strings";

pub const OLDER_REQUIRED: &str = "The :attribute field is required.";
pub const OLDER_ACCEPTED: &str = "The :attribute field must be accepted.";
pub const OLDER_EMAIL: &str = "The :attribute field must be a valid email address.";
pub const OLDER_NUMBER: &str = "The :attribute field must be a number.";
pub const OLDER_CHOICE: &str = "The selected :attribute is invalid.";
pub const OLDER_LENGTH: &str = "The :attribute field must not be greater than :max characters.";
pub const OLDER_LINES: [&str; 6] = [
    OLDER_REQUIRED,
    OLDER_ACCEPTED,
    OLDER_EMAIL,
    OLDER_NUMBER,
    OLDER_CHOICE,
    OLDER_LENGTH,
];

pub type UiLines = BTreeMap<String, String>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveLocale {
    pub code: String,
    pub name: String,
    pub endonym: Option<String>,
    pub regional: Option<String>,
    pub rtl: bool,
}

impl From<Locale> for ActiveLocale {
    fn from(locale: Locale) -> Self {
        Self {
            code: locale.code,
            name: locale.name,
            endonym: locale.endonym,
            regional: locale.regional,
            rtl: locale.rtl,
        }
    }
}

pub fn default_locale() -> String {
    std::env::var("APP_LOCALE")
        .ok()
        .filter(|code| !code.is_empty())
        .unwrap_or_else(|| "en".to_owned())
}

pub fn is_blank(text: &str) -> bool {
    matches!(text.trim(), "" | "<p></p>")
}

pub fn text_in<'a>(texts: &'a Value, locale: &str) -> Option<&'a Value> {
    texts.get(locale).filter(|value| match value {
        Value::Null => false,
        Value::String(text) => !is_blank(text),
        Value::Array(items) => !items.is_empty(),
        _ => true,
    })
}

pub fn text_or_default<'a>(texts: &'a Value, locale: &str) -> Option<&'a Value> {
    text_in(texts, locale).or_else(|| text_in(texts, &default_locale()))
}

pub fn current_locale() -> String {
    context::get_hidden(LOCALE_KEY).unwrap_or_else(default_locale)
}

pub fn set_current_locale(code: &str) {
    context::add_hidden(LOCALE_KEY, code.to_owned());
}

pub async fn use_locale(code: &str) {
    set_current_locale(code);
    laravel::view::share("locale", code);
    laravel::view::share("locale_dir", locale_direction(Some(code)).await);
    laravel::view::share(UI_STRINGS_VIEW_KEY, ui_lines(code).await);
}

pub async fn with_locale<T>(code: &str, work: impl IntoFuture<Output = T>) -> T {
    let previous = current_locale();
    set_current_locale(code);
    let output = work.await;
    set_current_locale(&previous);

    output
}

pub async fn active_locales() -> Arc<Vec<ActiveLocale>> {
    loaded_locales(context::get_hidden::<u64>(LOCALES_VERSION_KEY).unwrap_or_default()).await
}

#[laravel::once]
async fn loaded_locales(_version: u64) -> Arc<Vec<ActiveLocale>> {
    if let Ok(Some(locales)) = cache::get::<Vec<ActiveLocale>>(LOCALES_CACHE_KEY).await {
        return Arc::new(main_language_first(locales));
    }

    let Ok(rows) = Locale::query()
        .filter(Locale::active.eq(true))
        .order_by(Locale::id)
        .get()
        .await
    else {
        return Arc::new(Vec::new());
    };

    let locales: Vec<ActiveLocale> = rows.into_iter().map(ActiveLocale::from).collect();
    cache::put(LOCALES_CACHE_KEY, &locales, 3650.days()).await.ok();

    Arc::new(main_language_first(locales))
}

fn main_language_first(mut locales: Vec<ActiveLocale>) -> Vec<ActiveLocale> {
    let main = default_locale();
    locales.sort_by_key(|locale| locale.code != main);

    locales
}

pub async fn flush_locales() {
    cache::forget(LOCALES_CACHE_KEY).await.ok();
    let version = context::get_hidden::<u64>(LOCALES_VERSION_KEY).unwrap_or_default();
    context::add_hidden(LOCALES_VERSION_KEY, version + 1);
}

pub async fn active_locale(code: &str) -> Option<ActiveLocale> {
    active_locales()
        .await
        .iter()
        .find(|locale| locale.code == code)
        .cloned()
}

pub async fn active_locale_codes() -> laravel::Result<Vec<String>> {
    Ok(active_locales()
        .await
        .iter()
        .map(|locale| locale.code.clone())
        .collect())
}

pub async fn is_active_locale(code: &str) -> bool {
    active_locales().await.iter().any(|locale| locale.code == code)
}

pub async fn is_multilingual() -> laravel::Result<bool> {
    Ok(active_locales().await.len() > 1)
}

pub async fn locale_name(code: Option<&str>) -> Option<String> {
    active_locale(&code.map_or_else(current_locale, str::to_owned))
        .await
        .map(|locale| locale.name)
}

pub async fn locale_endonym(code: Option<&str>) -> Option<String> {
    active_locale(&code.map_or_else(current_locale, str::to_owned))
        .await
        .and_then(|locale| locale.endonym)
}

pub async fn locale_regional(code: Option<&str>) -> Option<String> {
    active_locale(&code.map_or_else(current_locale, str::to_owned))
        .await
        .and_then(|locale| locale.regional)
        .filter(|regional| !regional.is_empty() && regional != "0")
}

pub async fn locale_direction(code: Option<&str>) -> &'static str {
    match active_locale(&code.map_or_else(current_locale, str::to_owned)).await {
        Some(locale) if locale.rtl => "rtl",
        _ => "ltr",
    }
}

fn split_url(url: &str) -> (&str, &str, &str) {
    let path_start = url.find("://").map_or(0, |scheme_end| {
        url[scheme_end + 3..]
            .find(['/', '?', '#'])
            .map_or(url.len(), |slash| scheme_end + 3 + slash)
    });
    let rest = &url[path_start..];
    let path_end = rest.find(['?', '#']).unwrap_or(rest.len());

    (&url[..path_start], &rest[..path_end], &rest[path_end..])
}

pub fn url_path(url: &str) -> &str {
    split_url(url).1
}

pub fn first_segment(path: &str) -> &str {
    path.trim_start_matches('/').split('/').next().unwrap_or_default()
}

pub fn without_first_segment(path: &str) -> String {
    let trimmed = path.trim_start_matches('/');
    let rest = trimmed.split_once('/').map_or("", |(_, rest)| rest);

    format!("/{rest}")
}

pub async fn localized_url(url: &str, locale: &str) -> String {
    let (origin, path, suffix) = split_url(url);
    let path = if is_active_locale(first_segment(path)).await {
        without_first_segment(path)
    } else {
        format!("/{}", path.trim_start_matches('/'))
    };

    format!("{origin}{}{suffix}", prefixed(&path, locale))
}

fn prefixed(path: &str, locale: &str) -> String {
    let path = path.trim_end_matches('/');

    match (locale == default_locale(), path) {
        (true, "") => "/".to_owned(),
        (true, _) => path.to_owned(),
        (false, _) => format!("/{locale}{path}"),
    }
}

pub fn template_local_url(path: &str) -> String {
    let (_, path, suffix) = split_url(path);

    format!("{}{suffix}", prefixed(path, &current_locale()))
}

pub async fn url(path: &str) -> String {
    localized_url(path, &current_locale()).await
}

pub fn strip_default_locale(url: &str) -> String {
    let (origin, path, suffix) = split_url(url);
    let path = if first_segment(path) == default_locale() {
        without_first_segment(path)
    } else {
        format!("/{}", path.trim_start_matches('/'))
    };

    format!("{origin}{path}{suffix}")
}

pub fn lines_from(settings: &SiteSettings, locale: &str) -> UiLines {
    settings
        .get("ui_translations")
        .and_then(|translations| translations.get(locale))
        .and_then(Value::as_object)
        .map(|lines| {
            lines
                .iter()
                .filter_map(|(key, value)| match value {
                    Value::String(line) if !line.is_empty() => Some((key.clone(), line.clone())),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

pub async fn ui_lines(locale: &str) -> UiLines {
    match SiteSettings::current().await {
        Ok(settings) => lines_from(&settings, locale),
        Err(_) => UiLines::new(),
    }
}

pub fn upper_first(value: &str) -> String {
    let mut characters = value.chars();
    characters
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(characters).collect())
}

pub fn replace_placeholders(line: &str, replacements: &[(&str, &str)]) -> String {
    if replacements.is_empty() {
        return line.to_owned();
    }

    let mut patterns: Vec<(String, String)> = replacements
        .iter()
        .flat_map(|(name, value)| {
            [
                (format!(":{}", upper_first(name)), upper_first(value)),
                (format!(":{}", name.to_uppercase()), value.to_uppercase()),
                (format!(":{name}"), (*value).to_owned()),
            ]
        })
        .collect();
    patterns.sort_by_key(|(pattern, _)| std::cmp::Reverse(pattern.len()));

    let mut output = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(index) = rest.find(':') {
        output.push_str(&rest[..index]);
        rest = &rest[index..];
        match patterns.iter().find(|(pattern, _)| rest.starts_with(pattern.as_str())) {
            Some((pattern, value)) => {
                output.push_str(value);
                rest = &rest[pattern.len()..];
            }
            None => {
                output.push(':');
                rest = &rest[1..];
            }
        }
    }
    output.push_str(rest);

    output
}

pub fn translate(lines: &UiLines, key: &str, replacements: &[(&str, &str)]) -> String {
    replace_placeholders(lines.get(key).map_or(key, String::as_str), replacements)
}

pub const fn phrase(text: &'static str) -> &'static str {
    text
}

pub async fn t(key: &str) -> String {
    t_with(key, &[]).await
}

pub async fn t_with(key: &str, replacements: &[(&str, &str)]) -> String {
    translate(&ui_lines(&current_locale()).await, key, replacements)
}

pub async fn t_or_older(key: &str, older: &str, replacements: &[(&str, &str)]) -> String {
    let lines = ui_lines(&current_locale()).await;
    let known = if lines.contains_key(key) || !lines.contains_key(older) {
        key
    } else {
        older
    };

    translate(&lines, known, replacements)
}

pub fn template_error_text(state: &State, message: String) -> String {
    let line = |key: &str| {
        state
            .lookup(UI_STRINGS_VIEW_KEY)
            .and_then(|lines| lines.get_attr(key).ok())
            .filter(|line| !line.is_undefined() && !line.is_none())
            .map(|line| line.to_string())
    };

    if let Some(translated) = line(&message) {
        return translated;
    }

    let Some(start) = message.find(|character: char| character.is_ascii_digit()) else {
        return message;
    };
    let end = message[start..]
        .find(|character: char| !character.is_ascii_digit())
        .map_or(message.len(), |length| start + length);
    let number = &message[start..end];

    ["max", "min"]
        .iter()
        .find_map(|name| {
            let key = format!("{}:{name}{}", &message[..start], &message[end..]);

            line(&key).map(|translated| replace_placeholders(&translated, &[(name, number)]))
        })
        .unwrap_or(message)
}

pub fn template_t(state: &State, key: String, replace: Kwargs) -> Result<String, TemplateError> {
    let mut values = Vec::new();
    for name in replace.args() {
        let value: TemplateValue = replace.get(name)?;
        values.push((name.to_owned(), value.to_string()));
    }
    replace.assert_all_used()?;

    let line = state
        .lookup(UI_STRINGS_VIEW_KEY)
        .and_then(|lines| lines.get_attr(&key).ok())
        .filter(|line| !line.is_undefined() && !line.is_none())
        .map_or(key, |line| line.to_string());

    let replacements: Vec<(&str, &str)> = values
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();

    Ok(replace_placeholders(&line, &replacements))
}
