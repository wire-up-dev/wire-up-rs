use std::fs::File;
use std::io::Read;
use std::path::Path;

use laravel::crypt;
use laravel::db::{self, Json, Values};
use laravel::model::update;
use serde::Serialize;
use serde_json::{Map, Value, json};
use zip::ZipArchive;

use crate::integrations;
use crate::localization;
use crate::models::{Media, RecordType, Role};
use crate::services::role_presets::{RECORD_TYPE_GRANTEES, record_type_actions};
use crate::services::site_bundle::{self, MANIFEST_ENTRY, SITE_ENTRY, TableColumns, USERSTAMP_COLUMNS};
use crate::services::{block_html_sanitizer, php_passkeys, redirects, settings, site_fonts, svg_sanitizer, webhooks};

const INSERT_CHUNK: usize = 200;

const TIMESTAMP_COLUMNS: [&str; 2] = ["created_at", "updated_at"];

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct MediaReport {
    pub expected: usize,
    pub present: usize,
    pub missing: Vec<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Report {
    pub manifest: Value,
    pub problems: Vec<String>,
    pub tables: Vec<(String, usize)>,
    pub media: MediaReport,
    pub accounts: bool,
    pub imported: bool,
}

impl Report {
    pub fn table(&self, table: &str) -> usize {
        self.tables
            .iter()
            .find(|(name, _)| name == table)
            .map_or(0, |(_, count)| *count)
    }
}

struct MediaAudit {
    report: MediaReport,
    sources: Vec<String>,
    refused: Vec<String>,
}

pub async fn inspect(path: &Path, keep_private_settings: bool) -> laravel::Result<Report> {
    run(path, None, true, keep_private_settings, true).await
}

pub async fn import(path: &Path, owner_id: Option<i64>, keep_private_settings: bool) -> laravel::Result<Report> {
    run(path, owner_id, false, keep_private_settings, true).await
}

pub async fn inspect_any_version(path: &Path) -> laravel::Result<Report> {
    run(path, None, true, false, false).await
}

pub async fn import_any_version(
    path: &Path,
    owner_id: Option<i64>,
    keep_private_settings: bool,
) -> laravel::Result<Report> {
    run(path, owner_id, false, keep_private_settings, false).await
}

async fn run(
    path: &Path,
    owner_id: Option<i64>,
    dry_run: bool,
    keep_private_settings: bool,
    check_migrations: bool,
) -> laravel::Result<Report> {
    let unreadable = || laravel::Error::msg(format!("Unable to read the bundle at {}.", path.display()));
    let file = File::open(path).map_err(|_| unreadable())?;
    let mut zip = ZipArchive::new(file).map_err(|_| unreadable())?;
    let manifest = entry(&mut zip, MANIFEST_ENTRY)?;
    let site = entry(&mut zip, SITE_ENTRY)?;
    let mut problems = site_bundle::incompatibilities_with(&manifest, check_migrations).await?;
    let accounts = site.get("users").is_some_and(Value::is_array) && !keep_private_settings;
    let tables = site_bundle::tables(accounts)
        .into_iter()
        .map(|table| (table.to_owned(), rows_of(&site, table).len()))
        .collect::<Vec<_>>();
    let audit = audit_media(&zip, rows_of(&site, "media"));

    if !audit.report.missing.is_empty() {
        problems.push(format!(
            "{} media file(s) named in the bundle are not inside it.",
            audit.report.missing.len()
        ));
    }

    if !audit.refused.is_empty() {
        problems.push(format!(
            "{} media file(s) in the bundle aren’t a kind of file the media library accepts.",
            audit.refused.len()
        ));
    }

    let mut report = Report {
        manifest,
        problems,
        tables,
        media: audit.report,
        accounts,
        imported: false,
    };

    if dry_run || !report.problems.is_empty() {
        return Ok(report);
    }

    replace(&site, owner_id, keep_private_settings, accounts).await?;
    restore_media(&mut zip, &audit.sources).await?;
    grant_record_type_abilities().await?;
    flush_caches().await?;
    if let Err(error) = site_fonts::queue_copy().await {
        tracing::warn!("The imported site's fonts could not be queued for copying: {error}");
    }

    report.imported = true;

    Ok(report)
}

fn entry(zip: &mut ZipArchive<File>, name: &str) -> laravel::Result<Value> {
    let mut contents = String::new();
    let mut file = zip
        .by_name(name)
        .map_err(|_| laravel::Error::msg(format!("The bundle is missing {name}.")))?;
    let unreadable = || laravel::Error::msg(format!("The bundle has an unreadable {name}."));

    file.read_to_string(&mut contents).map_err(|_| unreadable())?;

    match serde_json::from_str::<Value>(&contents) {
        Ok(value) if value.is_object() || value.is_array() => Ok(value),
        _ => Err(unreadable()),
    }
}

fn rows_of<'a>(site: &'a Value, table: &str) -> &'a [Value] {
    site.get(table).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn audit_media(zip: &ZipArchive<File>, media: &[Value]) -> MediaAudit {
    let mut sources = Vec::new();
    let mut missing = Vec::new();
    let mut refused = Vec::new();

    for item in media {
        let source = item
            .get("source")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();

        if source.is_empty() || !site_bundle::is_safe_relative_path(&source) || zip.index_for_name(&source).is_none() {
            missing.push(source);

            continue;
        }

        if !source.starts_with("media/") || !site_bundle::is_accepted_media_file(&source) {
            refused.push(source);

            continue;
        }

        sources.push(source);
    }

    MediaAudit {
        report: MediaReport {
            expected: media.len(),
            present: sources.len(),
            missing,
        },
        sources,
        refused,
    }
}

async fn replace(
    site: &Value,
    owner_id: Option<i64>,
    keep_private_settings: bool,
    accounts: bool,
) -> laravel::Result<()> {
    db::transaction(async |_| {
        let kept = if keep_private_settings {
            let private = integrations::unexported_keys();

            site_bundle::read_table("settings")
                .await?
                .into_iter()
                .filter(|row| {
                    row.get("key")
                        .and_then(Value::as_str)
                        .is_some_and(|key| private.contains(&key))
                })
                .collect()
        } else {
            Vec::new()
        };

        let tables = site_bundle::tables(accounts);

        if accounts {
            db::table("sessions").delete().await?;
            db::table("password_reset_tokens").delete().await?;
        } else {
            db::table("revisions").delete().await?;
        }

        for table in tables.iter().rev() {
            db::table(*table).delete().await?;
        }

        for table in tables {
            let columns = TableColumns::of(table).await?;
            let rows = rows_of(site, table)
                .iter()
                .map(|row| row.as_object().cloned().unwrap_or_default())
                .filter_map(|row| {
                    if table == "passkeys" {
                        php_passkeys::native_row(row)
                    } else {
                        Some(row)
                    }
                });
            let mut prepared = rows
                .map(|row| prepare_row(table, row, owner_id, accounts))
                .collect::<laravel::Result<Vec<_>>>()?;

            if table == "settings" && keep_private_settings {
                prepared = with_kept_settings(prepared, kept.clone());
            }

            insert(table, &columns, &prepared).await?;
        }

        Ok(())
    })
    .await
}

async fn insert(table: &str, columns: &TableColumns, rows: &[Map<String, Value>]) -> laravel::Result<()> {
    let mut batch: Vec<Values> = Vec::new();
    let mut batch_keys: Vec<String> = Vec::new();

    for row in rows {
        let keys = columns.keys(row);

        if !batch.is_empty() && (keys != batch_keys || batch.len() == INSERT_CHUNK) {
            db::table(table).insert(std::mem::take(&mut batch)).await?;
        }

        batch_keys = keys;
        batch.push(columns.values(row));
    }

    if !batch.is_empty() {
        db::table(table).insert(batch).await?;
    }

    Ok(())
}

fn with_kept_settings(rows: Vec<Map<String, Value>>, kept: Vec<Map<String, Value>>) -> Vec<Map<String, Value>> {
    let private = integrations::unexported_keys();
    let mut rows = rows
        .into_iter()
        .filter(|row| {
            !row.get("key")
                .and_then(Value::as_str)
                .is_some_and(|key| private.contains(&key))
        })
        .collect::<Vec<_>>();
    let mut next = rows.iter().filter_map(numeric_id).max().unwrap_or(0).max(0) + 1;

    for row in rows.iter_mut().filter(|row| numeric_id(row).is_none()) {
        row.insert("id".to_owned(), json!(next));
        next += 1;
    }

    for (id, mut row) in (next..).zip(kept) {
        row.insert("id".to_owned(), json!(id));
        rows.push(row);
    }

    rows
}

fn numeric_id(row: &Map<String, Value>) -> Option<i64> {
    match row.get("id")? {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

fn prepare_row(
    table: &str,
    mut row: Map<String, Value>,
    owner_id: Option<i64>,
    accounts: bool,
) -> laravel::Result<Map<String, Value>> {
    for column in USERSTAMP_COLUMNS.iter().filter(|_| !accounts) {
        if let Some(value) = row.get_mut(*column)
            && !value.is_null()
        {
            *value = json!(owner_id);
        }
    }

    if table == "users" {
        for column in ["two_factor_secret", "two_factor_recovery_codes"] {
            let encrypted = match row.get(column).and_then(Value::as_str) {
                Some(plain) => json!(crypt::encrypt_string(plain)?),
                None => Value::Null,
            };

            row.insert(column.to_owned(), encrypted);
        }

        row.insert("remember_token".to_owned(), Value::Null);
    }

    if table == "webhooks" {
        let secret = match row.get("secret").and_then(Value::as_str) {
            Some(plain) => plain.to_owned(),
            None => webhooks::generate_secret(),
        };

        row.insert("secret".to_owned(), json!(crypt::encrypt_string(&secret)?));
    }

    for column in TIMESTAMP_COLUMNS {
        if let Some(value) = row.get_mut(column)
            && value.is_null()
        {
            *value = json!(laravel::now().timestamp().to_string());
        }
    }

    if table == "record_types" {
        let fields = normalize_fields(row.get("fields").unwrap_or(&Value::Null));

        row.insert("fields".to_owned(), Value::String(fields));
    }

    if table == "blocks"
        && let Some(content) = row.get("content").filter(|content| !content.is_null())
    {
        let block_type = row.get("type").and_then(Value::as_str).unwrap_or_default();
        let sanitized = sanitized_block_content(block_type, content);

        row.insert("content".to_owned(), Value::String(sanitized));
    }

    let key = row.get("key").and_then(Value::as_str).unwrap_or_default().to_owned();

    if table == "settings"
        && integrations::is_secret(&key)
        && let Some(Value::String(stored)) = row.get("value")
    {
        let decoded = serde_json::from_str::<Value>(stored).unwrap_or(Value::Null);
        let encrypted = settings::encrypt_value(&key, &decoded)?;

        row.insert("value".to_owned(), Value::String(encrypted.to_string()));
    }

    Ok(row)
}

fn decoded(value: &Value) -> Value {
    match value {
        Value::String(text) => serde_json::from_str(text).unwrap_or(Value::Null),
        other => other.clone(),
    }
}

fn sanitized_block_content(block_type: &str, content: &Value) -> String {
    let content = match decoded(content) {
        Value::Object(map) => map,
        _ => Map::new(),
    };

    Value::Object(block_html_sanitizer::for_block(block_type, content)).to_string()
}

fn normalize_fields(fields: &Value) -> String {
    let locale = localization::default_locale();
    let normalize = |field: Value| match field {
        Value::Object(mut field) => {
            let label = field.get("label").cloned().unwrap_or(Value::Null);

            if !label.is_object() && !label.is_array() {
                let text = match label {
                    Value::String(text) => text,
                    Value::Number(number) => number.to_string(),
                    Value::Bool(true) => "1".to_owned(),
                    _ => String::new(),
                };

                field.insert("label".to_owned(), json!({ locale.clone(): text }));
            }

            Value::Object(field)
        }
        other => other,
    };

    match decoded(fields) {
        Value::Array(items) => Value::Array(items.into_iter().map(normalize).collect()).to_string(),
        Value::Object(map) => {
            Value::Object(map.into_iter().map(|(key, field)| (key, normalize(field))).collect()).to_string()
        }
        _ => "[]".to_owned(),
    }
}

async fn restore_media(zip: &mut ZipArchive<File>, sources: &[String]) -> laravel::Result<()> {
    let private = Media::query()
        .filter(Media::is_private.eq(true))
        .get()
        .await?
        .into_iter()
        .map(|media| media.source)
        .collect::<Vec<_>>();

    for source in sources {
        let mut contents = Vec::new();

        zip.by_name(source)
            .map_err(|error| laravel::Error::msg(error.to_string()))?
            .read_to_end(&mut contents)?;

        if site_bundle::is_svg(source) {
            contents = String::from_utf8(contents)
                .ok()
                .and_then(|svg| svg_sanitizer::sanitize(&svg).ok())
                .map(String::into_bytes)
                .unwrap_or_default();
        }

        let is_private = private.contains(source);

        laravel::storage::disk(site_bundle::media_disk(is_private))?
            .put(source, contents)
            .await?;
    }

    Ok(())
}

pub async fn grant_record_type_abilities() -> laravel::Result<()> {
    let keys = RecordType::query()
        .get()
        .await?
        .into_iter()
        .map(|record_type| record_type.key)
        .collect::<Vec<_>>();
    let roles = Role::query()
        .filter(Role::key.is_in(RECORD_TYPE_GRANTEES))
        .get()
        .await?;

    for mut role in roles {
        let mut abilities = role.abilities.0.clone();

        for key in &keys {
            let prefix = format!("records.{key}.");

            if abilities.iter().any(|ability| ability.starts_with(&prefix)) {
                continue;
            }

            abilities.extend(
                record_type_actions(&role.key)
                    .iter()
                    .map(|action| format!("{prefix}{action}")),
            );
        }

        if abilities != role.abilities.0 {
            update!(role {
                abilities: Json(abilities)
            })
            .await?;
        }
    }

    Ok(())
}

async fn flush_caches() -> laravel::Result<()> {
    settings::flush().await?;
    localization::flush_locales().await;
    redirects::forget().await;

    Ok(())
}
