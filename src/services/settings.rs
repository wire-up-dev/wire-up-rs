use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use laravel::model::create;
use laravel::time::ToSpan;
use laravel::{cache, context, crypt, db};
use serde_json::{Value, json};

use crate::integrations;
use crate::models::Setting;
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::page_cache;

pub const CACHE_KEY: &str = "site-config";

const VERSION_KEY: &str = "settings.version";

const PREVIEW_KEY: &str = "settings.preview";

const UNREADABLE_KEY: &str = "settings.unreadable";

pub type SettingsMap = BTreeMap<String, Value>;

pub async fn cached() -> laravel::Result<Arc<SettingsMap>> {
    loaded(context::get_hidden::<u64>(VERSION_KEY).unwrap_or_default()).await
}

#[laravel::once]
async fn loaded(_version: u64) -> laravel::Result<Arc<SettingsMap>> {
    let stored = match cache::get::<SettingsMap>(CACHE_KEY).await {
        Ok(Some(stored)) => stored,
        Ok(None) => match rows(None).await {
            Ok(stored) => {
                cache::put(CACHE_KEY, &stored, 3650.days()).await.ok();
                stored
            }
            Err(error) => unreadable(&error).await,
        },
        Err(_) => match rows(None).await {
            Ok(stored) => stored,
            Err(error) => unreadable(&error).await,
        },
    };

    let mut settings = decrypted(stored);
    settings.extend(context::get_hidden::<SettingsMap>(PREVIEW_KEY).unwrap_or_default());

    Ok(Arc::new(settings))
}

pub fn preview(values: SettingsMap) {
    context::add_hidden(PREVIEW_KEY, values);
    renew();
}

fn renew() {
    context::add_hidden(
        VERSION_KEY,
        context::get_hidden::<u64>(VERSION_KEY).unwrap_or_default() + 1,
    );
}

async fn unreadable(error: &laravel::Error) -> SettingsMap {
    let missing = match db::default_connection() {
        Ok(connection) => matches!(connection.schema().has_table("settings").await, Ok(false)),
        Err(_) => false,
    };

    if !missing {
        context::add_hidden(UNREADABLE_KEY, error.to_string());
    }

    SettingsMap::new()
}

pub async fn read_failure() -> laravel::Result<Option<String>> {
    cached().await?;

    Ok(context::get_hidden(UNREADABLE_KEY))
}

pub async fn stored(key: &str) -> laravel::Result<SettingsMap> {
    Ok(decrypted(rows(Some(&[key])).await?))
}

pub async fn uncached(keys: &[&str]) -> laravel::Result<SettingsMap> {
    Ok(rows(Some(keys)).await.map(decrypted).unwrap_or_default())
}

pub async fn unreadable_integrations() -> laravel::Result<BTreeSet<&'static str>> {
    Ok(rows(Some(&integrations::secret_keys()))
        .await?
        .into_iter()
        .filter(|(_, value)| {
            value
                .as_str()
                .is_some_and(|payload| !payload.is_empty() && crypt::decrypt_string(payload).is_err())
        })
        .filter_map(|(key, _)| integrations::owner_of(&key))
        .collect())
}

pub async fn get(key: &str) -> laravel::Result<Option<Value>> {
    let settings = cached().await?;

    Ok(path(&settings, key).cloned())
}

pub fn path<'a>(settings: &'a SettingsMap, key: &str) -> Option<&'a Value> {
    let mut segments = key.split('.');
    let mut value = settings.get(segments.next()?)?;

    for segment in segments {
        value = match value {
            Value::Object(map) => map.get(segment)?,
            Value::Array(items) => items.get(segment.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }

    Some(value)
}

pub async fn set(values: impl IntoIterator<Item = (String, Value)>) -> laravel::Result<Vec<String>> {
    let values = values.into_iter().collect::<Vec<_>>();
    let changed = db::transaction(async |_| {
        let mut changed = Vec::new();

        for (key, value) in &values {
            let existing = Setting::query().filter(Setting::key.eq(key.as_str())).first().await?;
            let stored = existing
                .as_ref()
                .and_then(|setting| setting.value.clone())
                .unwrap_or(Value::Null);
            let unchanged_secret = value.as_str() != Some("") && decrypt_value(key, &stored) == *value;
            let next = if unchanged_secret {
                stored.clone()
            } else {
                encrypt_value(key, value)?
            };

            if existing.is_some() && next == stored {
                continue;
            }

            let value = (!next.is_null()).then_some(next);

            Setting::update_or_create(Setting::key.eq(key.as_str()), create!(Setting { value, .. })).await?;
            changed.push(key.clone());
        }

        Ok(changed)
    })
    .await?;

    flush().await?;

    Ok(changed)
}

pub async fn update(values: impl IntoIterator<Item = (String, Value)>) -> laravel::Result<Vec<String>> {
    let changed = set(values).await?;

    if !changed.is_empty() {
        entry(ActivityEvent::SettingsUpdated)
            .properties(json!({ "keys": changed }))
            .record()
            .await;
    }

    Ok(changed)
}

pub async fn flush() -> laravel::Result<()> {
    cache::forget(CACHE_KEY).await?;
    context::forget_hidden(UNREADABLE_KEY);
    renew();
    page_cache::flush().await
}

pub fn encrypt_value(key: &str, value: &Value) -> laravel::Result<Value> {
    match value {
        Value::String(plain) if integrations::is_secret(key) && !plain.is_empty() => {
            Ok(Value::String(crypt::encrypt_string(plain)?))
        }
        other => Ok(other.clone()),
    }
}

pub fn decrypt_value(key: &str, value: &Value) -> Value {
    let Value::String(payload) = value else {
        return value.clone();
    };

    if !integrations::is_secret(key) || payload.is_empty() {
        return value.clone();
    }

    match crypt::decrypt_string(payload) {
        Ok(plain) => Value::String(plain),
        Err(_) => {
            laravel::report(laravel::Error::msg(format!(
                "The saved {key} setting can’t be decrypted, usually because APP_KEY changed. Enter it again."
            )));

            Value::String(String::new())
        }
    }
}

async fn rows(keys: Option<&[&str]>) -> laravel::Result<SettingsMap> {
    let mut query = Setting::query();

    if let Some(keys) = keys {
        query = query.filter(Setting::key.is_in(keys.iter().copied()));
    }

    Ok(query
        .get()
        .await?
        .into_iter()
        .map(|setting| (setting.key, setting.value.unwrap_or(Value::Null)))
        .collect())
}

fn decrypted(mut settings: SettingsMap) -> SettingsMap {
    for (key, value) in &mut settings {
        if integrations::is_secret(key) {
            *value = decrypt_value(key, value);
        }
    }

    settings
}
