use std::collections::{BTreeMap, BTreeSet};

use laravel::db;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::localization;
use crate::models::{FieldPlacement, FieldType, RecordType};
use crate::services::field_errors;
use crate::services::record_type_presets as presets;
use crate::services::record_types::{self, Attributes, RESERVED_FIELD_KEYS, RESERVED_PREFIXES};

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub fn flag(value: &Value, key: &str) -> bool {
    match value.get(key) {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_i64() == Some(1),
        Some(Value::String(raw)) => raw == "1" || raw == "true",
        _ => false,
    }
}

pub fn prefills(value: &Value) -> Value {
    match text(value, "prefills") {
        kind @ ("title" | "description") => Value::from(kind),
        _ => Value::Null,
    }
}

pub fn placement_value(field: &Value) -> &'static str {
    FieldPlacement::from_value(text(field, "placement"))
        .unwrap_or(FieldPlacement::Sidebar)
        .value()
}

fn is_prefix(prefix: &str) -> bool {
    !prefix.is_empty()
        && prefix.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

fn is_field_key(key: &str) -> bool {
    let mut bytes = key.bytes();

    bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

fn same_name(name: &str) -> String {
    name.trim().to_lowercase()
}

async fn repeated_names(types: &[Value]) -> laravel::Result<BTreeSet<usize>> {
    let submitted: BTreeMap<i64, String> = types
        .iter()
        .filter_map(|kind| Some((kind.get("id")?.as_i64()?, same_name(text(kind, "name")))))
        .collect();
    let mut taken = BTreeSet::new();
    let mut unchanged = BTreeSet::new();

    for stored in RecordType::query().get().await? {
        let name = same_name(&stored.name);

        if submitted.get(&stored.id).is_none_or(|new_name| *new_name == name) {
            unchanged.insert(stored.id);
            taken.insert(name);
        }
    }

    Ok(types
        .iter()
        .enumerate()
        .filter(|(_, kind)| {
            let id = kind.get("id").and_then(Value::as_i64);

            !id.is_some_and(|id| unchanged.contains(&id)) && !taken.insert(same_name(text(kind, "name")))
        })
        .map(|(index, _)| index)
        .collect())
}

async fn check_type(
    errors: &mut InvalidInput,
    base: &str,
    kind: &Value,
    repeated: bool,
    link_targets: &BTreeSet<String>,
    locales: &[String],
) -> laravel::Result<bool> {
    let id = kind.get("id").and_then(Value::as_i64);
    let name = text(kind, "name").trim();

    if name.is_empty() {
        errors.add(format!("{base}.name"), localization::t("Enter a name.").await);
    } else if name.chars().count() > 255 {
        errors.add(format!("{base}.name"), field_errors::too_long("name", 255).await);
    } else if repeated {
        errors.add(
            format!("{base}.name"),
            localization::t_with("You already have a content type called “:name”.", &[("name", name)]).await,
        );
    }

    if let Some(translations) = kind.get("translations").and_then(Value::as_object) {
        for (code, translated) in translations {
            if translated.as_str().unwrap_or_default().chars().count() > 255 {
                errors.add(
                    format!("{base}.translations.{code}"),
                    field_errors::too_long("name", 255).await,
                );
            }
        }
    }

    let prefix = text(kind, "slug_prefix");
    let prefix_error = if prefix.is_empty() {
        Some(localization::t("Enter a web address.").await)
    } else if prefix.chars().count() > 255 {
        Some(field_errors::too_long("web address", 255).await)
    } else if !is_prefix(prefix) {
        Some(localization::t("Use lowercase letters, numbers and hyphens only.").await)
    } else if RESERVED_PREFIXES.contains(&prefix) || locales.iter().any(|code| code == prefix) {
        Some(localization::t("That web address is reserved. Choose another.").await)
    } else if RecordType::query()
        .filter(RecordType::slug_prefix.eq(prefix) & RecordType::id.ne(id.unwrap_or(0)))
        .exists()
        .await?
    {
        Some(localization::t("That web address is already in use.").await)
    } else {
        None
    };

    let prefix_refused = prefix_error.is_some();
    if let Some(message) = prefix_error {
        errors.add(format!("{base}.slug_prefix"), message);
    }

    let fields = kind
        .get("fields")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut seen_keys: BTreeMap<String, usize> = BTreeMap::new();

    for field in &fields {
        *seen_keys.entry(text(field, "key").to_owned()).or_insert(0) += 1;
    }

    for (position, field) in fields.iter().enumerate() {
        let field_base = format!("{base}.fields.{position}");
        let label = text(field, "label");
        let number = (position + 1).to_string();
        let display = if label.is_empty() {
            localization::t_with("field :n", &[("n", &number)]).await
        } else {
            label.to_owned()
        };
        let key = text(field, "key");

        if key.is_empty() {
            errors.add(
                format!("{field_base}.key"),
                localization::t_with("Enter a key for “:label”.", &[("label", &display)]).await,
            );
        } else if seen_keys.get(key).copied().unwrap_or(0) > 1 {
            errors.add(
                format!("{field_base}.key"),
                localization::t("Each field needs a unique key.").await,
            );
        } else if !is_field_key(key) {
            errors.add(
                format!("{field_base}.key"),
                localization::t(
                    "Field keys must start with a letter and use lowercase letters, numbers and underscores.",
                )
                .await,
            );
        } else if RESERVED_FIELD_KEYS.contains(&key) {
            errors.add(
                format!("{field_base}.key"),
                localization::t("That field key is reserved. Choose another.").await,
            );
        }

        if label.trim().is_empty() {
            errors.add(
                format!("{field_base}.label"),
                localization::t_with("Enter a label for field :n.", &[("n", &number)]).await,
            );
        } else if label.chars().count() > 255 {
            errors.add(
                format!("{field_base}.label"),
                field_errors::too_long("label", 255).await,
            );
        }

        let field_type = FieldType::from_value(text(field, "type"));

        if field_type.is_none() {
            errors.add(format!("{field_base}.type"), localization::t("Choose a type.").await);
        }

        if text(field, "help").chars().count() > 500 {
            errors.add(format!("{field_base}.help"), field_errors::too_long("help", 500).await);
        }

        let target = text(field, "record_type");

        if field_type == Some(FieldType::Relationship) && target.is_empty() {
            errors.add(
                format!("{field_base}.record_type"),
                localization::t("Choose which content type this field links to.").await,
            );
        } else if !target.is_empty() && !link_targets.contains(target) {
            errors.add(
                format!("{field_base}.record_type"),
                localization::t("Choose a saved content type to link to.").await,
            );
        }

        if FieldPlacement::from_value(text(field, "placement")).is_none() {
            errors.add(
                format!("{field_base}.placement"),
                localization::t("Choose an option from the list.").await,
            );
        }
    }

    Ok(prefix_refused)
}

async fn check(types: &[Value], locales: &[String]) -> laravel::Result<InvalidInput> {
    let mut errors = InvalidInput::new();
    let link_targets: BTreeSet<String> = types
        .iter()
        .map(|kind| text(kind, "key").to_owned())
        .filter(|key| !key.is_empty())
        .collect();
    let mut prefix_errors = BTreeSet::new();
    let repeated = repeated_names(types).await?;

    for (index, kind) in types.iter().enumerate() {
        let base = format!("types.{index}");
        if check_type(
            &mut errors,
            &base,
            kind,
            repeated.contains(&index),
            &link_targets,
            locales,
        )
        .await?
        {
            prefix_errors.insert(index);
        }
    }

    if errors.is_empty() {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();

        for kind in types {
            *counts.entry(text(kind, "slug_prefix")).or_insert(0) += 1;
        }

        for (index, kind) in types.iter().enumerate() {
            if counts.get(text(kind, "slug_prefix")).copied().unwrap_or(0) > 1 && !prefix_errors.contains(&index) {
                errors.add(
                    format!("types.{index}.slug_prefix"),
                    localization::t("Each content type needs its own web address.").await,
                );
            }
        }
    }

    Ok(errors)
}

fn stored_fields(fields: &[Value], locale: &str) -> Vec<Value> {
    fields
        .iter()
        .map(|field| {
            let kind = text(field, "type");
            let field_type = FieldType::from_value(kind);
            let options: Vec<String> = text(field, "options")
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect();
            let mut stored = json!({
                "key": text(field, "key"),
                "type": kind,
                "label": { locale: text(field, "label") },
                "required": flag(field, "required"),
                "translatable": flag(field, "translatable") && field_type.is_none_or(FieldType::can_be_translated),
                "column": flag(field, "column"),
                "sortable": flag(field, "sortable"),
                "searchable": flag(field, "searchable"),
                "filterable": flag(field, "filterable"),
                "help": text(field, "help"),
                "options": options,
                "prefills": prefills(field),
                "placement": placement_value(field),
            });

            if field_type == Some(FieldType::Relationship) {
                stored["record_type"] = Value::from(text(field, "record_type"));
                stored["multiple"] = Value::Bool(flag(field, "multiple"));
            }

            stored
        })
        .collect()
}

fn names(kind: &Value) -> BTreeMap<String, String> {
    kind.get("translations")
        .and_then(Value::as_object)
        .map(|translations| {
            translations
                .iter()
                .map(|(code, name)| (code.clone(), name.as_str().unwrap_or_default().to_owned()))
                .collect()
        })
        .unwrap_or_default()
}

fn attributes(kind: &Value, position: u32, locale: &str) -> Attributes {
    let admin_only = flag(kind, "admin_only");
    let bookable = flag(kind, "bookable") && !admin_only;
    let sellable = flag(kind, "sellable") && !bookable && !admin_only;
    let fields = stored_fields(
        kind.get("fields")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default(),
        locale,
    );

    Attributes {
        slug_prefix: text(kind, "slug_prefix").to_owned(),
        icon: text(kind, "icon").to_owned(),
        name: text(kind, "name").trim().to_owned(),
        breadcrumbs: flag(kind, "breadcrumbs"),
        has_detail_page: kind
            .get("has_detail_page")
            .is_none_or(|_| flag(kind, "has_detail_page")),
        has_index_page: flag(kind, "has_index_page"),
        sellable,
        bookable,
        admin_only,
        fields: Value::Array(with_extra_fields(fields, sellable, bookable)),
        position,
    }
}

fn with_extra_fields(fields: Vec<Value>, sellable: bool, bookable: bool) -> Vec<Value> {
    if sellable {
        presets::with_sellable_fields(fields)
    } else if bookable {
        presets::with_bookable_fields(fields)
    } else {
        fields
    }
}

async fn store_new(kind: &Value, attributes: Attributes) -> laravel::Result<RecordType> {
    let base = record_types::key_base(text(kind, "key"), &attributes.name);
    let key = record_types::unique_key(&base).await?;

    record_types::create(&key, attributes).await
}

pub async fn save(types: &[Value]) -> laravel::Result<usize> {
    let locale = localization::default_locale();
    let locales = localization::active_locale_codes().await?;
    let errors = check(types, &locales).await?;

    if !errors.is_empty() {
        return Err(errors.into());
    }

    db::transaction(async |_| {
        let mut redirects_added = 0;
        for (position, kind) in types.iter().enumerate() {
            let attributes = attributes(kind, u32::try_from(position).unwrap_or(u32::MAX), &locale);
            let existing = match kind.get("id").and_then(Value::as_i64) {
                Some(id) => RecordType::query().filter(RecordType::id.eq(id)).first().await?,
                None => None,
            };
            let record_type = match existing {
                Some(record_type) => {
                    let (updated, added) = Box::pin(record_types::update(record_type, attributes)).await?;
                    redirects_added += added;
                    updated
                }
                None => store_new(kind, attributes).await?,
            };

            record_types::sync_name_translations(record_type.id, &names(kind)).await?;
        }

        Ok(redirects_added)
    })
    .await
}

fn settled_field(field: &Value, existing: Option<&RecordType>) -> Value {
    let mut settled = field.clone();
    let field_type = FieldType::from_value(text(field, "type"));

    if let Some(options) = field.get("options").and_then(Value::as_array) {
        let lines: Vec<&str> = options.iter().filter_map(Value::as_str).collect();
        settled["options"] = Value::from(lines.join("\n"));
    }
    if field.get("translatable").is_none() {
        settled["translatable"] = Value::from(field_type.is_some_and(FieldType::is_translatable_by_default));
    }
    if text(field, "placement").is_empty() {
        let current = existing.and_then(|existing| {
            existing
                .field_list()
                .iter()
                .find(|current| current.get("key") == field.get("key"))
                .map(|current| existing.placement_for(current))
        });
        let default = field_type.map_or(FieldPlacement::Sidebar, FieldType::default_placement);
        settled["placement"] = Value::from(current.unwrap_or(default).value());
    }

    settled
}

fn settle_fields(kind: &mut Value, existing: Option<&RecordType>) {
    if let Some(fields) = kind.get_mut("fields").and_then(Value::as_array_mut) {
        for field in fields {
            *field = settled_field(field, existing);
        }
    }
}

fn keep_other_labels(fields: &mut Value, existing: &RecordType) {
    for field in fields.as_array_mut().into_iter().flatten() {
        let stored = existing
            .field_list()
            .iter()
            .find(|current| current.get("key") == field.get("key"))
            .and_then(|current| current.get("label"))
            .and_then(Value::as_object)
            .cloned();

        if let (Some(mut labels), Some(given)) = (stored, field["label"].as_object_mut()) {
            labels.append(given);
            *given = labels;
        }
    }
}

async fn check_one(kind: &Value, own_key: &str) -> laravel::Result<()> {
    let locales = localization::active_locale_codes().await?;
    let mut link_targets: BTreeSet<String> = RecordType::query().pluck(RecordType::key).await?.into_iter().collect();
    link_targets.insert(own_key.to_owned());
    let repeated = !repeated_names(std::slice::from_ref(kind)).await?.is_empty();
    let mut errors = InvalidInput::new();
    check_type(&mut errors, "type", kind, repeated, &link_targets, &locales).await?;

    if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
}

pub async fn add(kind: &Map<String, Value>) -> laravel::Result<RecordType> {
    let mut kind = Value::Object(kind.clone());
    settle_fields(&mut kind, None);
    if text(&kind, "icon").is_empty() {
        kind["icon"] = Value::from("rectangle-stack");
    }
    let base = record_types::key_base(text(&kind, "key"), text(&kind, "name").trim());
    check_one(&kind, &record_types::unique_key(&base).await?).await?;

    let last = RecordType::query()
        .order_by(RecordType::position.desc())
        .first()
        .await?
        .map(|record_type| record_type.position);
    let attributes = attributes(
        &kind,
        last.map_or(0, |position| position.saturating_add(1)),
        &localization::default_locale(),
    );

    db::transaction(async |_| {
        let record_type = store_new(&kind, attributes.clone()).await?;
        record_types::sync_name_translations(record_type.id, &names(&kind)).await?;

        Ok(record_type)
    })
    .await
}

pub async fn change(record_type: RecordType, changes: &Map<String, Value>) -> laravel::Result<RecordType> {
    let mut kind = json!({
        "id": record_type.id,
        "key": record_type.key,
        "name": record_type.name,
        "slug_prefix": record_type.slug_prefix,
        "icon": record_type.icon,
        "breadcrumbs": record_type.breadcrumbs,
        "has_detail_page": record_type.has_detail_page,
        "has_index_page": record_type.has_index_page,
        "sellable": record_type.sellable,
        "bookable": record_type.bookable,
        "admin_only": record_type.admin_only,
    });
    for (field, value) in changes {
        if !["id", "key"].contains(&field.as_str()) {
            kind[field] = value.clone();
        }
    }
    settle_fields(&mut kind, Some(&record_type));
    check_one(&kind, &record_type.key).await?;

    let mut attributes = attributes(&kind, record_type.position, &localization::default_locale());
    if changes.contains_key("fields") {
        keep_other_labels(&mut attributes.fields, &record_type);
    } else {
        let stored = record_type
            .fields
            .as_ref()
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        attributes.fields = Value::Array(with_extra_fields(
            stored,
            attributes.sellable && !record_type.sellable,
            attributes.bookable && !record_type.bookable,
        ));
    }

    db::transaction(async |_| {
        let (updated, _) = Box::pin(record_types::update(record_type.clone(), attributes.clone())).await?;
        record_types::sync_name_translations(updated.id, &names(&kind)).await?;

        Ok(updated)
    })
    .await
}
