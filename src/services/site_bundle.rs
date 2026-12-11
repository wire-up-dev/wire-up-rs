use std::borrow::Cow;

use laravel::db::{self, Driver, Row, Value as DbValue, Values};
use laravel::time::{Timestamp, civil, tz};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub const FORMAT: i64 = 1;
pub const APP: &str = "wire-up-rs";

pub const MANIFEST_ENTRY: &str = "manifest.json";

pub const SITE_ENTRY: &str = "site.json";

pub const TABLES: [&str; 13] = [
    "locales",
    "settings",
    "categories",
    "media",
    "record_types",
    "pages",
    "records",
    "blocks",
    "slugs",
    "translations",
    "mediables",
    "categorizables",
    "redirects",
];

pub const DERIVED_MEDIA_KEYS: [&str; 2] = ["preview", "crop_src"];

pub const USERSTAMP_COLUMNS: [&str; 2] = ["created_by", "updated_by"];

pub const MEDIA_DISK: &str = "public";

pub const PRIVATE_MEDIA_DISK: &str = "local";

const ACCEPTED_EXTENSIONS: &[&str] = &[
    "7z", "asc", "avf", "avi", "conf", "csv", "def", "divx", "doc", "docx", "dot", "epub", "f4v", "gem", "gif", "gtar",
    "gz", "heic", "heif", "hif", "in", "ini", "jfif", "jpe", "jpeg", "jpg", "list", "log", "lrf", "lrv", "m2a", "m3a",
    "m4v", "moov", "mov", "mp2", "mp2a", "mp3", "mp4", "mp4v", "mpg4", "mpga", "odp", "ods", "odt", "oga", "ogg",
    "opus", "pdf", "png", "pot", "pps", "ppt", "pptx", "ppz", "qt", "qtvr", "rar", "rtf", "spx", "svg", "svgz", "tar",
    "text", "txt", "wav", "webp", "xla", "xlc", "xld", "xll", "xlm", "xls", "xlsx", "xlt", "xlw", "zip", "zipx",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MediaManifest {
    pub count: u64,
    pub bytes: u64,
    pub missing: Vec<String>,
}

pub fn is_safe_relative_path(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') || path.contains('\\') {
        return false;
    }

    let mut characters = path.chars();

    if characters.next().is_some_and(|first| first.is_ascii_alphabetic()) && characters.next() == Some(':') {
        return false;
    }

    !path.split('/').any(|segment| segment == "..")
}

pub fn extension(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);

    name.rsplit_once('.')
        .map(|(_, extension)| extension.to_lowercase())
        .unwrap_or_default()
}

pub fn is_accepted_media_file(path: &str) -> bool {
    ACCEPTED_EXTENSIONS.contains(&extension(path).as_str())
}

pub fn is_svg(path: &str) -> bool {
    matches!(extension(path).as_str(), "svg" | "svgz")
}

pub fn media_disk(is_private: bool) -> &'static str {
    if is_private { PRIVATE_MEDIA_DISK } else { MEDIA_DISK }
}

pub async fn applied_migrations() -> laravel::Result<i64> {
    let count = db::table("migrations").count().await?;

    Ok(i64::try_from(count).unwrap_or(i64::MAX))
}

pub fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub async fn manifest(tables: &[(&str, usize)], with_secrets: bool, media: MediaManifest) -> laravel::Result<Value> {
    let tables = tables
        .iter()
        .map(|(table, count)| ((*table).to_owned(), json!(count)))
        .collect::<Map<String, Value>>();

    Ok(json!({
        "format": FORMAT,
        "app": APP,
        "app_version": app_version(),
        "migrations": applied_migrations().await?,
        "exported_at": laravel::now().strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        "with_secrets": with_secrets,
        "tables": tables,
        "media": media,
    }))
}

pub async fn incompatibilities(manifest: &Value) -> laravel::Result<Vec<String>> {
    incompatibilities_with(manifest, true).await
}

pub async fn incompatibilities_with(manifest: &Value, check_migrations: bool) -> laravel::Result<Vec<String>> {
    let mut problems = Vec::new();
    let format = manifest.get("format");

    if format.and_then(Value::as_i64) != Some(FORMAT) {
        let given = match format {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Number(number)) => number.to_string(),
            Some(Value::Bool(flag)) => if *flag { "1" } else { "" }.to_owned(),
            _ => "?".to_owned(),
        };

        problems.push(format!(
            "This bundle uses format {given}; this install reads format {FORMAT}."
        ));
    }

    if let Some(migrations) = manifest
        .get("migrations")
        .and_then(Value::as_i64)
        .filter(|_| check_migrations && manifest.get("app").and_then(Value::as_str) == Some(APP))
    {
        let applied = applied_migrations().await?;

        if migrations > applied {
            problems.push(format!(
                "The bundle comes from a newer install ({migrations} migrations against {applied} here). Update this site first."
            ));
        }
    }

    Ok(problems)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnKind {
    Integer,
    Float,
    Boolean,
    Json,
    Timestamp,
    Date,
    Text,
}

impl ColumnKind {
    fn of(type_name: &str) -> Self {
        let name = type_name.to_lowercase();

        if name.starts_with("tinyint(1)") || name == "boolean" || name == "bool" {
            Self::Boolean
        } else if name.contains("json") {
            Self::Json
        } else if name.contains("timestamp") || name.contains("datetime") {
            Self::Timestamp
        } else if name == "date" {
            Self::Date
        } else if name.contains("int") || name.contains("serial") {
            Self::Integer
        } else if ["float", "double", "real", "numeric", "decimal"]
            .iter()
            .any(|kind| name.contains(kind))
        {
            Self::Float
        } else {
            Self::Text
        }
    }
}

#[derive(Clone, Debug)]
pub struct TableColumns(pub Vec<(String, ColumnKind)>);

impl TableColumns {
    pub async fn of(table: &str) -> laravel::Result<Self> {
        let columns = db::default_connection()?.schema().columns(table).await?;

        Ok(Self(
            columns
                .into_iter()
                .map(|column| {
                    let kind = ColumnKind::of(&column.type_name);

                    (column.name, kind)
                })
                .collect(),
        ))
    }

    pub fn has(&self, column: &str) -> bool {
        self.0.iter().any(|(name, _)| name == column)
    }

    pub fn read(&self, row: &Row) -> laravel::Result<Map<String, Value>> {
        let names = row.column_names().into_iter().map(str::to_owned).collect::<Vec<_>>();
        let mut values = Map::new();

        for name in names {
            let kind = self
                .0
                .iter()
                .find(|(column, _)| *column == name)
                .map_or(ColumnKind::Text, |(_, kind)| *kind);
            let value = read_value(row, &name, kind)?;

            values.insert(name, value);
        }

        Ok(values)
    }

    pub fn values(&self, row: &Map<String, Value>) -> Values {
        self.0
            .iter()
            .filter_map(|(column, kind)| row.get(column).map(|value| (column, write_value(value, *kind))))
            .fold(Values::new(), |values, (column, value)| values.set(column, value))
    }

    pub fn keys(&self, row: &Map<String, Value>) -> Vec<String> {
        self.0
            .iter()
            .filter(|(column, _)| row.contains_key(column))
            .map(|(column, _)| column.clone())
            .collect()
    }
}

pub async fn read_table(table: &str) -> laravel::Result<Vec<Map<String, Value>>> {
    let columns = TableColumns::of(table).await?;
    let order = if columns.has("id") { " ORDER BY id" } else { "" };
    let rows = db::default_connection()?
        .query(db::AssertSqlSafe(format!("SELECT * FROM {table}{order}")))
        .select()
        .await?;

    rows.iter().map(|row| columns.read(row)).collect()
}

pub async fn reset_sequences(tables: &[&str]) -> laravel::Result<()> {
    let connection = db::default_connection()?;

    if connection.driver() != Driver::Postgres {
        return Ok(());
    }

    for table in tables {
        if !TableColumns::of(table).await?.has("id") {
            continue;
        }

        connection
            .query(db::AssertSqlSafe(format!(
                "SELECT setval(pg_get_serial_sequence('{table}', 'id'), GREATEST(COALESCE((SELECT MAX(id) FROM {table}), 0) + 1, nextval(pg_get_serial_sequence('{table}', 'id'))), false)"
            )))
            .select()
            .await?;
    }

    Ok(())
}

fn read_value(row: &Row, name: &str, kind: ColumnKind) -> laravel::Result<Value> {
    Ok(match kind {
        ColumnKind::Integer => json!(row.try_get::<Option<i64>>(name)?),
        ColumnKind::Float => json!(row.try_get::<Option<f64>>(name)?),
        ColumnKind::Boolean => json!(row.try_get::<Option<bool>>(name)?),
        ColumnKind::Json => match row.try_get::<Option<Value>>(name)? {
            Some(value) => Value::String(value.to_string()),
            None => Value::Null,
        },
        ColumnKind::Timestamp => {
            let formatted = match row.try_get::<Option<Timestamp>>(name) {
                Ok(value) => value.map(|value| value.strftime("%Y-%m-%d %H:%M:%S").to_string()),
                Err(_) => row
                    .try_get::<Option<civil::DateTime>>(name)?
                    .map(|value| value.strftime("%Y-%m-%d %H:%M:%S").to_string()),
            };

            json!(formatted)
        }
        ColumnKind::Date => json!(row.try_get::<Option<civil::Date>>(name)?.map(|date| date.to_string())),
        ColumnKind::Text => json!(row.try_get::<Option<String>>(name)?),
    })
}

fn write_value(value: &Value, kind: ColumnKind) -> DbValue<'static> {
    match kind {
        ColumnKind::Integer => DbValue::BigInteger(as_integer(value)),
        ColumnKind::Float => DbValue::Double(match value {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.trim().parse().ok(),
            Value::Bool(flag) => Some(f64::from(u8::from(*flag))),
            _ => None,
        }),
        ColumnKind::Boolean => DbValue::Boolean(match value {
            Value::Bool(flag) => Some(*flag),
            Value::Number(number) => Some(number.as_f64().is_some_and(|number| number != 0.0)),
            Value::String(text) => Some(!matches!(text.trim(), "" | "0" | "false")),
            _ => None,
        }),
        ColumnKind::Json => match value {
            Value::Null => DbValue::Json(None),
            Value::String(text) => DbValue::json(serde_json::from_str::<Value>(text).unwrap_or_else(|_| value.clone())),
            other => DbValue::json(other.clone()),
        },
        ColumnKind::Timestamp => match value {
            Value::String(text) => match parse_timestamp(text) {
                Some(timestamp) => DbValue::Timestamp(Some(timestamp)),
                None => DbValue::Text(Some(Cow::Owned(text.clone()))),
            },
            _ => DbValue::Timestamp(None),
        },
        ColumnKind::Date => DbValue::Date(value.as_str().and_then(|text| text.get(..10)?.parse().ok())),
        ColumnKind::Text => DbValue::Text(match value {
            Value::Null => None,
            Value::String(text) => Some(Cow::Owned(text.clone())),
            Value::Bool(flag) => Some(Cow::Borrowed(if *flag { "1" } else { "0" })),
            other => Some(Cow::Owned(other.to_string())),
        }),
    }
}

fn as_integer(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|number| number as i64)),
        Value::String(text) => text.trim().parse().ok(),
        Value::Bool(flag) => Some(i64::from(*flag)),
        _ => None,
    }
}

fn parse_timestamp(text: &str) -> Option<Timestamp> {
    text.parse::<Timestamp>().ok().or_else(|| {
        text.parse::<civil::DateTime>()
            .ok()
            .and_then(|datetime| tz::Offset::UTC.to_timestamp(datetime).ok())
    })
}
