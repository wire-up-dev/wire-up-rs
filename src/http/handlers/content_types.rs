use std::collections::{BTreeMap, BTreeSet};

use laravel::auth::Auth;
use laravel::db;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Value, json};

use crate::http::handlers::users::{authorize, settings_saved, toast};
use crate::localization;
use crate::models::{FieldPlacement, FieldType, RecordType, User};
use crate::services::field_errors;
use crate::services::record_type_presets::{self as presets, label_in};
use crate::services::record_types::{self, Attributes, RESERVED_FIELD_KEYS, RESERVED_PREFIXES};
use crate::services::{deleted_records, feeds};

#[laravel::input]
#[validate(anyone)]
pub struct ContentTypesForm {
    #[serde(default)]
    types: Vec<Value>,
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn flag(value: &Value, key: &str) -> bool {
    match value.get(key) {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_i64() == Some(1),
        Some(Value::String(raw)) => raw == "1" || raw == "true",
        _ => false,
    }
}

fn prefills(value: &Value) -> Value {
    match text(value, "prefills") {
        kind @ ("title" | "description") => Value::from(kind),
        _ => Value::Null,
    }
}

fn placement_value(field: &Value) -> &'static str {
    FieldPlacement::from_value(text(field, "placement"))
        .unwrap_or(FieldPlacement::Sidebar)
        .value()
}

fn editor_field(field: &Value, placement: Option<&'static str>, locale: &str) -> Value {
    let options: Vec<&str> = field
        .get("options")
        .and_then(Value::as_array)
        .map(|options| options.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();

    json!({
        "key": text(field, "key"),
        "type": field.get("type").and_then(Value::as_str).unwrap_or("text"),
        "label": label_in(field, locale),
        "required": flag(field, "required"),
        "translatable": flag(field, "translatable"),
        "column": flag(field, "column"),
        "sortable": flag(field, "sortable"),
        "searchable": flag(field, "searchable"),
        "filterable": flag(field, "filterable"),
        "help": text(field, "help"),
        "options": options.join("\n"),
        "prefills": prefills(field),
        "record_type": text(field, "record_type"),
        "multiple": flag(field, "multiple"),
        "placement": placement.unwrap_or_else(|| placement_value(field)),
    })
}

async fn editor_type(record_type: &RecordType, locale: &str) -> laravel::Result<Value> {
    let fields: Vec<Value> = record_type
        .field_list()
        .iter()
        .map(|field| {
            editor_field(
                &Value::Object(field.clone()),
                Some(record_type.placement_for(field).value()),
                locale,
            )
        })
        .collect();

    Ok(json!({
        "id": record_type.id,
        "key": record_type.key,
        "name": record_type.name,
        "translations": record_types::name_translations(record_type.id).await?,
        "slug_prefix": record_type.slug_prefix,
        "icon": record_type.icon,
        "breadcrumbs": record_type.breadcrumbs,
        "has_detail_page": record_type.has_detail_page,
        "has_index_page": record_type.has_index_page,
        "sellable": record_type.sellable,
        "bookable": record_type.bookable,
        "admin_only": record_type.admin_only,
        "fields": fields,
        "feed_url": feeds::path(record_type)
            .map(|path| format!("{}{path}", laravel::config().app.url.trim_end_matches('/'))),
        "record_count": record_types::record_count(record_type).await?,
        "linked_from": record_types::linked_from_other_types(record_type).await?,
    }))
}

pub async fn edit(auth: Auth<User>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "settings.view").await?;
    let locale = localization::default_locale();
    let mut types = Vec::new();

    for record_type in RecordType::query()
        .order_by(RecordType::position.asc())
        .order_by(RecordType::id.asc())
        .get()
        .await?
    {
        types.push(editor_type(&record_type, &locale).await?);
    }

    let to_editor =
        |fields: Vec<Value>| -> Vec<Value> { fields.iter().map(|field| editor_field(field, None, &locale)).collect() };
    let preset_list: Vec<Value> = presets::all()
        .into_iter()
        .map(|preset| {
            json!({
                "key": preset.key,
                "name": preset.name,
                "slug_prefix": preset.slug_prefix,
                "icon": preset.icon,
                "sellable": preset.sellable,
                "fields": to_editor(preset.fields),
            })
        })
        .collect();
    let field_types: Vec<Value> = FieldType::ALL
        .iter()
        .map(|kind| {
            json!({
                "value": kind.value(),
                "label": kind.label(),
                "icon": kind.icon(),
                "translatable": kind.is_translatable_by_default(),
                "can_translate": kind.can_be_translated(),
                "placement": kind.default_placement().value(),
                "options": kind.supports_options(),
                "filterable": kind.is_filterable(),
                "list": kind.is_list(),
            })
        })
        .collect();
    let placements: Vec<Value> = FieldPlacement::ALL
        .iter()
        .map(|placement| json!({ "value": placement.value(), "label": placement.label() }))
        .collect();
    let extra_locales: Vec<Value> = localization::active_locales()
        .await
        .iter()
        .filter(|active| active.code != locale)
        .map(|active| json!({ "code": active.code, "name": active.name }))
        .collect();

    Ok(inertia::render(
        "Settings/ContentTypes",
        props! {
            types => types,
            presets => preset_list,
            sellable_fields => to_editor(presets::sellable_additions()),
            bookable_fields => to_editor(presets::bookable_additions()),
            field_types => field_types,
            placements => placements,
            extra_locales => extra_locales,
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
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

async fn check(types: &[Value], locales: &[String]) -> laravel::Result<InvalidInput> {
    let mut errors = InvalidInput::new();
    let link_targets: BTreeSet<&str> = types
        .iter()
        .map(|kind| text(kind, "key"))
        .filter(|key| !key.is_empty())
        .collect();
    let mut prefix_errors = BTreeSet::new();
    let repeated = repeated_names(types).await?;

    for (index, kind) in types.iter().enumerate() {
        let base = format!("types.{index}");
        let id = kind.get("id").and_then(Value::as_i64);
        let name = text(kind, "name").trim();

        if name.is_empty() {
            errors.add(format!("{base}.name"), localization::t("Enter a name.").await);
        } else if name.chars().count() > 255 {
            errors.add(format!("{base}.name"), field_errors::too_long("name", 255).await);
        } else if repeated.contains(&index) {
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
            Some(localization::t("Enter a URL prefix.").await)
        } else if prefix.chars().count() > 255 {
            Some(field_errors::too_long("URL prefix", 255).await)
        } else if !is_prefix(prefix) {
            Some(localization::t("Use lowercase letters, numbers and hyphens only.").await)
        } else if RESERVED_PREFIXES.contains(&prefix) || locales.iter().any(|code| code == prefix) {
            Some(localization::t("That URL prefix is reserved. Choose another.").await)
        } else if RecordType::query()
            .filter(RecordType::slug_prefix.eq(prefix) & RecordType::id.ne(id.unwrap_or(0)))
            .exists()
            .await?
        {
            Some(localization::t("That URL prefix is already in use.").await)
        } else {
            None
        };

        if let Some(message) = prefix_error {
            prefix_errors.insert(index);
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
                    localization::t("Each content type needs a unique URL prefix.").await,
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

pub async fn update(auth: Auth<User>, form: ValidRequest<ContentTypesForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let locale = localization::default_locale();
    let locales = localization::active_locale_codes().await?;
    let errors = check(&form.types, &locales).await?;

    if !errors.is_empty() {
        return Err(errors.into());
    }

    db::transaction(async |_| {
        for (position, kind) in form.types.iter().enumerate() {
            let admin_only = flag(kind, "admin_only");
            let bookable = flag(kind, "bookable") && !admin_only;
            let sellable = flag(kind, "sellable") && !bookable && !admin_only;
            let fields = stored_fields(
                kind.get("fields")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or_default(),
                &locale,
            );
            let fields = if sellable {
                presets::with_sellable_fields(fields)
            } else if bookable {
                presets::with_bookable_fields(fields)
            } else {
                fields
            };
            let attributes = Attributes {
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
                fields: Value::Array(fields),
                position: u32::try_from(position).unwrap_or(u32::MAX),
            };
            let existing = match kind.get("id").and_then(Value::as_i64) {
                Some(id) => RecordType::query().filter(RecordType::id.eq(id)).first().await?,
                None => None,
            };
            let record_type = match existing {
                Some(record_type) => Box::pin(record_types::update(record_type, attributes)).await?,
                None => {
                    let base = record_types::key_base(text(kind, "key"), &attributes.name);
                    let key = record_types::unique_key(&base).await?;
                    record_types::create(&key, attributes).await?
                }
            };

            record_types::sync_name_translations(record_type.id, &names(kind)).await?;
        }

        Ok(())
    })
    .await?;

    Ok(settings_saved().await)
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let record_type = RecordType::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    let deleted = deleted_records::count(&record_type).await?;
    let message = if deleted > 0 && record_types::record_count(&record_type).await? == 0 {
        toast(
            localization::t("Its deleted items can still be restored. Delete them for good first.").await,
            "danger",
            None,
        )
    } else if record_types::delete(record_type).await? {
        toast(localization::t("Content type deleted.").await, "success", None)
    } else {
        toast(
            localization::t("This content type is still in use.").await,
            "danger",
            None,
        )
    };

    Ok(Redirect::back().with("toast", message))
}
