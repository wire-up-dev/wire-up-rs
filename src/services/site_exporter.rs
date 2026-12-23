use std::collections::HashSet;
use std::fs::File;
use std::io::Write;
use std::path::Path;

use laravel::storage;
use laravel::stream::TryStreamExt;
use serde_json::{Map, Value};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::integrations;
use crate::services::deleted_records;
use crate::services::settings;
use crate::services::site_bundle::{self, DERIVED_MEDIA_KEYS, MANIFEST_ENTRY, MediaManifest, SITE_ENTRY};
use crate::services::site_settings::SiteSettings;
use crate::services::text_slug;

pub async fn bundle_name(timestamp: Option<&str>) -> laravel::Result<String> {
    let title: String = SiteSettings::current()
        .await?
        .title()
        .chars()
        .filter(|character| !matches!(character, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}'))
        .collect();
    let slug = text_slug::slug(&title);
    let name = if slug.is_empty() { "site".to_owned() } else { slug };
    let timestamp = match timestamp {
        Some(timestamp) => timestamp.to_owned(),
        None => laravel::now().strftime("%Y-%m-%d-%H%M%S").to_string(),
    };

    Ok(format!("{name}-{timestamp}.zip"))
}

pub async fn export(path: &Path, with_secrets: bool) -> laravel::Result<Value> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut site = Map::new();
    let mut counts = Vec::new();

    for table in site_bundle::tables(with_secrets) {
        let rows = rows(table, with_secrets).await?;

        counts.push((table, rows.len()));
        site.insert(
            table.to_owned(),
            Value::Array(rows.into_iter().map(Value::Object).collect()),
        );
    }

    let file = File::create(path)
        .map_err(|_| laravel::Error::msg(format!("Unable to write the bundle to {}.", path.display())))?;
    let mut zip = ZipWriter::new(file);
    let media = add_media(&mut zip, site.get("media")).await?;
    let manifest = site_bundle::manifest(&counts, with_secrets, media).await?;
    let options = SimpleFileOptions::default();

    zip.start_file(MANIFEST_ENTRY, options).map_err(zip_error)?;
    zip.write_all(manifest.to_string().as_bytes())?;
    zip.start_file(SITE_ENTRY, options).map_err(zip_error)?;
    zip.write_all(Value::Object(site).to_string().as_bytes())?;
    zip.finish().map_err(zip_error)?;

    Ok(manifest)
}

async fn rows(table: &str, with_secrets: bool) -> laravel::Result<Vec<Map<String, Value>>> {
    let rows = site_bundle::read_table(table)
        .await?
        .into_iter()
        .map(scrub_row)
        .collect::<Vec<_>>();

    if table == "users" {
        return Ok(rows.into_iter().map(decrypt_user).collect());
    }

    if table == "webhooks" {
        return Ok(rows.into_iter().map(decrypt_webhook).collect());
    }

    if table == "revisions" {
        return Ok(deleted_records::without_deleted(rows));
    }

    if table != "settings" {
        return Ok(rows);
    }

    if with_secrets {
        return Ok(rows.into_iter().map(decrypt_setting).collect());
    }

    let unexported = integrations::unexported_keys();

    Ok(rows
        .into_iter()
        .filter(|row| {
            !row.get("key")
                .and_then(Value::as_str)
                .is_some_and(|key| unexported.contains(&key))
        })
        .collect())
}

fn decrypted(row: &Map<String, Value>, column: &str) -> Value {
    row.get(column)
        .and_then(Value::as_str)
        .and_then(|stored| laravel::crypt::decrypt_string(stored).ok())
        .map_or(Value::Null, Value::String)
}

fn decrypt_user(mut row: Map<String, Value>) -> Map<String, Value> {
    for column in ["two_factor_secret", "two_factor_recovery_codes"] {
        let plain = decrypted(&row, column);

        row.insert(column.to_owned(), plain);
    }

    row.insert("remember_token".to_owned(), Value::Null);

    row
}

fn decrypt_webhook(mut row: Map<String, Value>) -> Map<String, Value> {
    let plain = decrypted(&row, "secret");

    row.insert("secret".to_owned(), plain);

    row
}

fn decrypt_setting(mut row: Map<String, Value>) -> Map<String, Value> {
    let key = row.get("key").and_then(Value::as_str).unwrap_or_default().to_owned();

    if !integrations::is_secret(&key) {
        return row;
    }

    if let Some(Value::String(stored)) = row.get("value") {
        let decoded = serde_json::from_str::<Value>(stored).unwrap_or(Value::Null);
        let plain = settings::decrypt_value(&key, &decoded);

        row.insert("value".to_owned(), Value::String(plain.to_string()));
    }

    row
}

fn scrub_row(mut row: Map<String, Value>) -> Map<String, Value> {
    for value in row.values_mut() {
        let Value::String(text) = value else {
            continue;
        };

        let trimmed = text.trim_start();

        if !trimmed.starts_with('{') && !trimmed.starts_with('[') {
            continue;
        }

        let Ok(decoded) = serde_json::from_str::<Value>(text) else {
            continue;
        };

        let scrubbed = scrub(decoded.clone());

        if scrubbed != decoded {
            *value = Value::String(scrubbed.to_string());
        }
    }

    row
}

fn scrub(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(key, _)| !DERIVED_MEDIA_KEYS.contains(&key.as_str()))
                .map(|(key, value)| (key, scrub(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(scrub).collect()),
        other => other,
    }
}

async fn add_media(zip: &mut ZipWriter<File>, media: Option<&Value>) -> laravel::Result<MediaManifest> {
    let mut manifest = MediaManifest::default();
    let items = media.and_then(Value::as_array).cloned().unwrap_or_default();
    let options = SimpleFileOptions::default().large_file(true);
    let mut added = HashSet::new();

    for item in items {
        let source = item
            .get("source")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let disk = storage::disk(site_bundle::media_disk(is_private(&item)))?;

        if source.is_empty() || !site_bundle::is_safe_relative_path(&source) || !disk.exists(&source).await? {
            manifest.missing.push(source);

            continue;
        }
        if !added.insert(source.clone()) {
            continue;
        }

        zip.start_file(source.as_str(), options).map_err(zip_error)?;

        let mut file = disk.read_stream(&source).await?;

        while let Some(chunk) = file.stream.try_next().await? {
            zip.write_all(&chunk)?;
        }

        manifest.count += 1;
        manifest.bytes += disk.size(&source).await?;
    }

    Ok(manifest)
}

pub(crate) fn is_private(item: &Value) -> bool {
    match item.get("is_private") {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|number| number != 0.0),
        Some(Value::String(text)) => !matches!(text.as_str(), "" | "0"),
        _ => false,
    }
}

pub(crate) fn zip_error(error: zip::result::ZipError) -> laravel::Error {
    laravel::Error::msg(error.to_string())
}
