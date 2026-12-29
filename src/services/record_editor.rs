use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::localization::{self, OLDER_REQUIRED};
use crate::models::behaviours::strip_tags;
use crate::models::{DURATION_FIELD, Field, FieldType, Record, RecordType, field_key, field_type};
use crate::services::content_editor::ContentForm;
use crate::services::editor_media::MediaRole;
use crate::services::record_view::is_email;

const STOCK_MAX: u64 = 1_000_000;

fn is_translated(field: &Field, kind: FieldType) -> bool {
    crate::models::is_translatable(field) && kind.can_be_translated()
}

fn options(field: &Field) -> Vec<String> {
    field
        .get("options")
        .and_then(Value::as_array)
        .map(|options| options.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

fn flag(field: &Field, key: &str) -> bool {
    field.get(key).is_some_and(crate::models::behaviours::truthy)
}

async fn target_type(field: &Field) -> laravel::Result<Option<RecordType>> {
    let key = field.get("record_type").and_then(Value::as_str).unwrap_or_default();

    RecordType::query().filter(RecordType::key.eq(key)).first().await
}

pub async fn editor_fields(record_type: &RecordType) -> laravel::Result<Vec<Value>> {
    let mut fields = Vec::new();

    for field in record_type.field_list() {
        let Some(kind) = field_type(&field) else {
            continue;
        };
        let key = field_key(&field);
        let target = if kind == FieldType::Relationship {
            target_type(&field).await?
        } else {
            None
        };

        fields.push(json!({
            "key": key,
            "type": kind.value(),
            "label": record_type.field_label(&field),
            "help": field.get("help").and_then(Value::as_str).unwrap_or_default(),
            "required": flag(&field, "required"),
            "translatable": is_translated(&field, kind),
            "compact": kind.is_compact(),
            "options": options(&field),
            "multiple": flag(&field, "multiple"),
            "linkable": kind != FieldType::Relationship || target.is_some(),
            "record_type_id": target.map(|target| target.id),
            "minutes": key == DURATION_FIELD && record_type.bookable,
        }));
    }

    Ok(fields)
}

pub fn without_required(record_type: &RecordType) -> RecordType {
    let mut relaxed = record_type.clone();
    relaxed.fields = Some(Value::Array(
        record_type
            .field_list()
            .into_iter()
            .map(|mut field| {
                field.remove("required");
                Value::Object(field)
            })
            .collect(),
    ));

    relaxed
}

pub fn media_roles(record_type: &RecordType, locales: &[String], published_locales: &[String]) -> Vec<MediaRole> {
    let default_locale = localization::default_locale();
    let mut roles = Vec::new();

    if !record_type.admin_only {
        roles.push(MediaRole::og_image(locales));
    }

    for field in record_type.field_list() {
        let Some(kind) = field_type(&field).filter(|kind| kind.is_media()) else {
            continue;
        };
        let translated = is_translated(&field, kind);
        let required_locales = match (flag(&field, "required"), translated) {
            (false, _) => Vec::new(),
            (true, true) if !published_locales.is_empty() => published_locales.to_vec(),
            (true, _) => vec![default_locale.clone()],
        };

        roles.push(MediaRole {
            role: field_key(&field),
            kinds: kind.accepts_media(),
            multiple: kind == FieldType::MediaGallery,
            locales: if translated {
                locales.to_vec()
            } else {
                vec![default_locale.clone()]
            },
            required_locales,
        });
    }

    roles
}

pub fn editor_data(record_type: &RecordType, data: Option<&Value>, locales: &[String]) -> Value {
    let stored = data.and_then(Value::as_object).cloned().unwrap_or_default();
    let mut data = Map::new();

    for field in record_type.field_list() {
        let Some(kind) = field_type(&field) else {
            continue;
        };
        if kind.is_media() {
            continue;
        }
        let key = field_key(&field);
        let value = stored.get(&key).cloned().unwrap_or(Value::Null);

        let value = if is_translated(&field, kind) {
            let texts = value.as_object().cloned().unwrap_or_default();
            Value::Object(
                locales
                    .iter()
                    .map(|locale| (locale.clone(), texts.get(locale).cloned().unwrap_or(Value::Null)))
                    .collect(),
            )
        } else if kind == FieldType::Relationship {
            json!(
                normalize_ids(&value)
                    .unwrap_or_default()
                    .iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
            )
        } else if kind.is_list() {
            json!(normalize_list(&value, None).unwrap_or_default())
        } else if kind == FieldType::Boolean {
            json!(crate::models::behaviours::truthy(&value))
        } else {
            value
        };
        data.insert(key, value);
    }

    Value::Object(data)
}

pub fn normalize_ids(value: &Value) -> Option<Vec<i64>> {
    let items = match value {
        Value::Array(items) => items.clone(),
        other => vec![other.clone()],
    };
    let mut ids = Vec::new();
    for item in items {
        let id = match &item {
            Value::Number(number) => number.as_f64().map(|number| number as i64),
            Value::String(text) => text.trim().parse::<f64>().ok().map(|number| number as i64),
            _ => None,
        }
        .unwrap_or_default();
        if id > 0 && !ids.contains(&id) {
            ids.push(id);
        }
    }

    (!ids.is_empty()).then_some(ids)
}

pub fn normalize_list(value: &Value, allowed: Option<&[String]>) -> Option<Vec<String>> {
    let items: Vec<String> = match value {
        Value::Array(items) => items.iter().map(scalar_text).collect(),
        Value::String(text) => text.split(',').map(str::to_owned).collect(),
        Value::Number(_) | Value::Bool(_) => vec![scalar_text(value)],
        _ => Vec::new(),
    };
    let mut clean: Vec<String> = Vec::new();
    for item in items {
        let item = item.trim().to_owned();
        if !item.is_empty() && allowed.is_none_or(|allowed| allowed.contains(&item)) && !clean.contains(&item) {
            clean.push(item);
        }
    }

    (!clean.is_empty()).then_some(clean)
}

fn scalar_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(true) => "1".to_owned(),
        _ => String::new(),
    }
}

fn is_blank(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
        _ => false,
    }
}

fn numeric(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok().filter(|number| number.is_finite()),
        _ => None,
    }
}

fn strip_money(value: &Value) -> Value {
    let Value::String(text) = value else {
        return value.clone();
    };
    let decimal_comma = text.rsplit_once(',').filter(|(whole, rest)| {
        !whole.contains(',')
            && !rest.contains('.')
            && (1..=2).contains(&rest.chars().filter(char::is_ascii_digit).count())
    });
    let text = match decimal_comma {
        Some((whole, rest)) => format!("{}.{rest}", whole.replace('.', "")),
        None => text.clone(),
    };
    let clean: String = text
        .chars()
        .filter(|character| character.is_ascii_digit() || *character == '.' || *character == '-')
        .collect();

    if text.trim().is_empty() {
        Value::Null
    } else if !clean.contains(|character: char| character.is_ascii_digit()) {
        Value::String(text)
    } else {
        Value::String(clean)
    }
}

fn is_url(text: &str) -> bool {
    let Some((scheme, rest)) = text.split_once("://") else {
        return false;
    };
    let mut characters = scheme.chars();

    characters.next().is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|character| character.is_ascii_alphanumeric() || "+.-".contains(character))
        && !rest.is_empty()
        && !rest.starts_with('/')
        && !text.chars().any(char::is_whitespace)
}

fn is_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| [3, 6, 8].contains(&hex.len()) && hex.chars().all(|character| character.is_ascii_hexdigit()))
}

fn is_date(text: &str) -> bool {
    let text = text.trim();

    text.parse::<laravel::time::civil::Date>().is_ok()
        || text.parse::<laravel::time::civil::DateTime>().is_ok()
        || text.parse::<laravel::time::Timestamp>().is_ok()
}

fn is_boolean(value: &Value) -> bool {
    match value {
        Value::Bool(_) => true,
        Value::Number(number) => number.as_i64().is_some_and(|number| number == 0 || number == 1),
        Value::String(text) => ["0", "1", "true", "false"].contains(&text.as_str()),
        _ => false,
    }
}

async fn type_error(kind: FieldType, field: &Field, value: &Value, label: &str) -> Option<String> {
    let text = value.as_str();
    let line = match kind {
        FieldType::Number | FieldType::Money if numeric(value).is_none() => "The :attribute field must be a number.",
        FieldType::Money if numeric(value).is_some_and(|amount| amount < 0.0) => "The :attribute can’t be negative.",
        FieldType::Url if !text.is_some_and(is_url) => "The :attribute field must be a valid URL.",
        FieldType::Email if !text.is_some_and(is_email) => "The :attribute field must be a valid email address.",
        FieldType::Color if !text.is_some_and(is_color) => "The :attribute field format is invalid.",
        FieldType::Boolean if !is_boolean(value) => "The :attribute field must be true or false.",
        FieldType::Date | FieldType::Datetime if !text.is_some_and(is_date) => {
            "The :attribute field must be a valid date."
        }
        FieldType::Select if !text.is_some_and(|text| options(field).iter().any(|option| option == text)) => {
            "The selected :attribute is invalid."
        }
        FieldType::Text | FieldType::Textarea | FieldType::RichText if text.is_none() => {
            "The :attribute field must be a string."
        }
        _ => return None,
    };

    Some(localization::t_with(line, &[("attribute", label)]).await)
}

async fn required(kind: FieldType, label: &str) -> String {
    let line = match kind {
        FieldType::Select | FieldType::MultiSelect | FieldType::Relationship => "Choose an option for :attribute.",
        FieldType::Date | FieldType::Datetime => "Pick a date for :attribute.",
        FieldType::Color => "Pick a color for :attribute.",
        FieldType::Tags => "Add at least one tag to :attribute.",
        _ => "Enter a value for :attribute.",
    };

    localization::t_or_older(line, OLDER_REQUIRED, label).await
}

pub fn apply_prefills(record_type: &RecordType, data: &Value, form: &mut ContentForm, locales: &[String]) {
    for field in record_type.field_list() {
        let target = field.get("prefills").and_then(Value::as_str).unwrap_or_default();
        if target != "title" && target != "description" {
            continue;
        }
        let key = field_key(&field);
        let translatable = crate::models::is_translatable(&field);

        for locale in locales {
            let source = if translatable {
                data.get(&key).and_then(|texts| texts.get(locale))
            } else {
                data.get(&key)
            }
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned();
            if source.is_empty() {
                continue;
            }

            let texts = if target == "title" {
                &mut form.title
            } else {
                &mut form.description
            };
            let current = texts.get(locale).cloned().flatten().unwrap_or_default();
            if current.trim().is_empty() {
                let value = if target == "title" {
                    source
                } else {
                    strip_tags(&source).chars().take(160).collect()
                };
                texts.insert(locale.clone(), Some(value));
            }
        }
    }
}

pub async fn check_data(
    errors: &mut InvalidInput,
    record_type: &RecordType,
    data: &Value,
    published_locales: &[String],
    locales: &[String],
) -> laravel::Result<Map<String, Value>> {
    let mut clean = Map::new();
    let default_locale = localization::default_locale();

    for field in record_type.field_list() {
        let Some(kind) = field_type(&field) else {
            continue;
        };
        if kind.is_media() {
            continue;
        }
        let key = field_key(&field);
        let label = field
            .get("label")
            .and_then(Value::as_object)
            .and_then(|labels| {
                labels
                    .get(&default_locale)
                    .and_then(Value::as_str)
                    .or_else(|| labels.values().find_map(Value::as_str))
            })
            .map_or_else(|| key.clone(), str::to_owned);
        let is_required = flag(&field, "required");
        let path = format!("data.{key}");
        let value = data.get(&key).cloned().unwrap_or(Value::Null);

        if kind == FieldType::Relationship {
            let ids = normalize_ids(&value);
            let count = ids.as_ref().map_or(0, Vec::len);
            let max = if flag(&field, "multiple") { 30 } else { 1 };
            if is_required && count == 0 {
                errors.add(&path, required(kind, &label).await);
            } else if count > max {
                errors.add(
                    &path,
                    localization::t_with(
                        "The :attribute field must not have more than :max items.",
                        &[("attribute", &label), ("max", &max.to_string())],
                    )
                    .await,
                );
            } else if let Some(ids) = &ids {
                let target = target_type(&field).await?.map_or(0, |target| target.id);
                let known = Record::query()
                    .filter(Record::id.is_in(ids.clone()) & Record::record_type_id.eq(target))
                    .count()
                    .await?;
                if known != ids.len() as u64 {
                    errors.add(
                        &path,
                        localization::t_with("The selected :attribute is invalid.", &[("attribute", &label)]).await,
                    );
                }
            }
            clean.insert(key, json!(ids));
            continue;
        }

        if kind.is_list() {
            let allowed = (kind == FieldType::MultiSelect).then(|| options(&field));
            let raw = normalize_list(&value, None).unwrap_or_default();
            if is_required && raw.is_empty() {
                errors.add(&path, required(kind, &label).await);
            } else if let Some(allowed) = &allowed
                && raw.iter().any(|item| !allowed.contains(item))
            {
                errors.add(
                    &path,
                    localization::t_with("The selected :attribute is invalid.", &[("attribute", &label)]).await,
                );
            } else if kind == FieldType::Tags && raw.iter().any(|tag| tag.chars().count() > 100) {
                errors.add(
                    &path,
                    localization::t_with(
                        "The :attribute field must not be greater than :max characters.",
                        &[("attribute", &label), ("max", "100")],
                    )
                    .await,
                );
            }
            clean.insert(key, json!(normalize_list(&value, allowed.as_deref())));
            continue;
        }

        if is_translated(&field, kind) {
            let mut texts = value.as_object().cloned().unwrap_or_default();
            for locale in locales {
                let entry = texts.get(locale).cloned().unwrap_or(Value::Null);
                let entry = if kind == FieldType::Money {
                    strip_money(&entry)
                } else {
                    entry
                };
                let locale_path = format!("{path}.{locale}");
                if is_blank(&entry) {
                    if is_required && published_locales.contains(locale) {
                        errors.add(&locale_path, required(kind, &label).await);
                    }
                } else if let Some(message) = type_error(kind, &field, &entry, &label).await {
                    errors.add(&locale_path, message);
                }
                texts.insert(locale.clone(), entry);
            }
            texts.retain(|_, entry| !entry.is_null());
            clean.insert(key, Value::Object(texts));
            continue;
        }

        let value = if kind == FieldType::Money {
            strip_money(&value)
        } else {
            value
        };
        if is_blank(&value) && kind != FieldType::Boolean {
            if is_required {
                errors.add(&path, required(kind, &label).await);
            }
            clean.insert(key, Value::Null);
            continue;
        }
        if !is_blank(&value)
            && let Some(message) = type_error(kind, &field, &value, &label).await
        {
            errors.add(&path, message);
        }

        let cleaned = match kind {
            FieldType::Boolean => json!(crate::models::behaviours::truthy(&value)),
            FieldType::Number | FieldType::Money => numeric(&value).map_or(Value::Null, |number| {
                if number.fract() == 0.0 && number.abs() < 9e15 {
                    json!(number as i64)
                } else {
                    json!(number)
                }
            }),
            _ => value,
        };
        clean.insert(key, cleaned);
    }

    Ok(clean)
}

pub async fn check_stock(errors: &mut InvalidInput, value: Option<&Value>) -> Option<u32> {
    let value = value.unwrap_or(&Value::Null);
    if is_blank(value) {
        return None;
    }
    let label = localization::t("stock").await;
    let number = numeric(value);

    match number {
        Some(number) if number.fract() != 0.0 => {
            errors.add(
                "stock",
                localization::t_with("The :attribute field must be an integer.", &[("attribute", &label)]).await,
            );
            None
        }
        Some(number) if number < 0.0 => {
            errors.add(
                "stock",
                localization::t_with(
                    "The :attribute field must be at least :min.",
                    &[("attribute", &label), ("min", "0")],
                )
                .await,
            );
            None
        }
        Some(number) if number > STOCK_MAX as f64 => {
            errors.add(
                "stock",
                localization::t_with(
                    "The :attribute field must not be greater than :max.",
                    &[("attribute", &label), ("max", &STOCK_MAX.to_string())],
                )
                .await,
            );
            None
        }
        Some(number) => Some(number as u32),
        None => {
            errors.add(
                "stock",
                localization::t_with("The :attribute field must be an integer.", &[("attribute", &label)]).await,
            );
            None
        }
    }
}
