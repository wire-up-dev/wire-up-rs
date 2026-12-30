use std::collections::{BTreeMap, HashMap};

use laravel::context;
use laravel::model::{BelongsTo, MorphTo};
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::localization;
use crate::models::behaviours::{Content, HasMedia};
use crate::models::{Media, MediaItemInput, Mediable, Record};
use crate::services::media_store;

pub const GALLERY_MAX: usize = 30;
const CAPTION_MAX: usize = 500;
const ALT_MAX: usize = 255;

pub type MediaInput = BTreeMap<String, BTreeMap<String, Vec<MediaItemInput>>>;

#[derive(Clone, Debug)]
pub struct MediaRole {
    pub role: String,
    pub kinds: &'static [&'static str],
    pub multiple: bool,
    pub locales: Vec<String>,
    pub required_locales: Vec<String>,
}

impl MediaRole {
    pub fn og_image(locales: &[String]) -> Self {
        Self {
            role: "og_image".to_owned(),
            kinds: &["image"],
            multiple: false,
            locales: locales.to_vec(),
            required_locales: Vec::new(),
        }
    }
}

pub fn item_json(media: &Media, crop: Option<&Value>, metadata: Option<&Value>) -> Value {
    let mut item = media_store::media_json(media);
    item["source"] = json!(media.source);
    item["crop"] = object_or_empty(crop);
    item["metadata"] = object_or_empty(metadata);

    item
}

fn object_or_empty(value: Option<&Value>) -> Value {
    value
        .filter(|value| value.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}))
}

pub async fn editor_media<C: HasMedia>(content: &C, roles: &[MediaRole]) -> laravel::Result<Value> {
    let rows = content.mediable_rows().await?;
    let mut media = Map::new();

    for role in roles {
        let mut localized = Map::new();
        for locale in &role.locales {
            let items: Vec<Value> = rows
                .iter()
                .filter(|row| row.role.as_deref() == Some(role.role.as_str()) && row.locale == *locale)
                .map(|row| item_json(&row.media, row.crop.as_ref(), row.metadata.as_ref()))
                .collect();
            localized.insert(locale.clone(), Value::Array(items));
        }
        media.insert(role.role.clone(), Value::Object(localized));
    }

    Ok(Value::Object(media))
}

pub fn clean_crop(crop: Option<&Value>) -> Option<Value> {
    let variants: Map<String, Value> = crop?
        .as_object()?
        .iter()
        .filter_map(|(variant, values)| {
            let values: Map<String, Value> = values
                .as_object()?
                .iter()
                .filter(|(key, value)| match key.as_str() {
                    "crop_w" | "crop_h" | "crop_x" | "crop_y" | "w" | "h" | "q" => value.is_number(),
                    "fm" => value
                        .as_str()
                        .is_some_and(|format| ["jpg", "png", "webp"].contains(&format)),
                    _ => false,
                })
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();

            (!values.is_empty()).then(|| (variant.clone(), Value::Object(values)))
        })
        .collect();

    (!variants.is_empty()).then_some(Value::Object(variants))
}

pub fn clean_metadata(metadata: Option<&Value>) -> Option<Value> {
    let metadata: Map<String, Value> = metadata?
        .as_object()?
        .iter()
        .filter_map(|(key, value)| {
            let text = value.as_str()?.trim();
            (matches!(key.as_str(), "caption" | "alt") && !text.is_empty()).then(|| (key.clone(), json!(text)))
        })
        .collect();

    (!metadata.is_empty()).then_some(Value::Object(metadata))
}

fn parse_items(value: &Value) -> Option<Vec<MediaItemInput>> {
    let list = match value {
        Value::Null => return Some(Vec::new()),
        Value::Array(list) => list.clone(),
        Value::Object(_) => vec![value.clone()],
        _ => return None,
    };

    list.into_iter()
        .filter(|item| !item.get("id").is_none_or(Value::is_null))
        .map(|item| serde_json::from_value::<MediaItemInput>(item).ok())
        .collect()
}

pub fn read_media(input: Option<&Value>, roles: &[MediaRole]) -> MediaInput {
    let mut media = MediaInput::new();

    for role in roles {
        let localized = input.and_then(|input| input.get(&role.role)).and_then(Value::as_object);
        let items = role.locales.iter().filter_map(|locale| {
            let mut items = parse_items(localized?.get(locale)?)?;
            items.truncate(if role.multiple { GALLERY_MAX } else { 1 });
            for item in &mut items {
                item.crop = clean_crop(item.crop.as_ref());
                item.metadata = clean_metadata(item.metadata.as_ref());
            }

            Some((locale.clone(), items))
        });
        media.insert(role.role.clone(), items.collect());
    }

    media
}

pub async fn check_media(errors: &mut InvalidInput, input: Option<&Value>, roles: &[MediaRole]) -> MediaInput {
    let mut checked = MediaInput::new();
    let Some(input) = input.and_then(Value::as_object) else {
        return checked;
    };

    for role in roles {
        let Some(localized) = input.get(&role.role).and_then(Value::as_object) else {
            continue;
        };

        let mut per_locale = BTreeMap::new();
        for locale in &role.locales {
            let Some(value) = localized.get(locale) else {
                continue;
            };
            let field = format!("media.{}.{locale}", role.role);
            let Some(mut items) = parse_items(value) else {
                errors.add(field, localization::t("Choose the files again.").await);
                continue;
            };

            items.truncate(if role.multiple { GALLERY_MAX } else { 1 });
            if let Err(message) = check_items(&mut items, role.kinds).await {
                errors.add(field, message);
                continue;
            }
            per_locale.insert(locale.clone(), items);
        }

        for locale in &role.required_locales {
            let filled = match per_locale.get(locale) {
                Some(items) => !items.is_empty(),
                None => localized.get(locale).is_some_and(|value| !value.is_null()),
            };
            if !filled {
                errors.add(
                    format!("media.{}.{locale}", role.role),
                    localization::t("Add at least one item.").await,
                );
            }
        }

        checked.insert(role.role.clone(), per_locale);
    }

    checked
}

async fn check_items(items: &mut [MediaItemInput], kinds: &[&str]) -> Result<(), String> {
    let ids: Vec<i64> = items.iter().map(|item| item.id).collect();
    let found: HashMap<i64, Media> = Media::query()
        .filter(Media::id.is_in(ids))
        .get()
        .await
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|media| (media.id, media))
        .collect();

    for item in items.iter_mut() {
        let Some(media) = found.get(&item.id) else {
            return Err(localization::t("One of these files no longer exists. Choose it again.").await);
        };
        if !kinds.contains(&media.r#type.as_str()) {
            return Err(localization::t("Choose a file of the right type.").await);
        }

        item.crop = clean_crop(item.crop.as_ref());
        item.metadata = clean_metadata(item.metadata.as_ref());

        let too_long = |key: &str, max: usize| {
            item.metadata
                .as_ref()
                .and_then(|metadata| metadata.get(key))
                .and_then(Value::as_str)
                .is_some_and(|text| text.chars().count() > max)
        };
        if too_long("caption", CAPTION_MAX) {
            return Err(localization::t("Captions must be 500 characters or fewer.").await);
        }
        if too_long("alt", ALT_MAX) {
            return Err(localization::t("Alt text must be 255 characters or fewer.").await);
        }
    }

    Ok(())
}

pub async fn sync_media<C: HasMedia>(content: &C, media: &MediaInput) -> laravel::Result<()> {
    for (role, localized) in media {
        for (locale, items) in localized {
            content.sync_media_for_role(role, locale, items).await?;
        }
    }

    Ok(())
}

pub fn merged_rows(stored: &[Value], input: &MediaInput) -> Vec<Value> {
    let replaced = |row: &Value| {
        input
            .get(row["role"].as_str().unwrap_or_default())
            .is_some_and(|localized| localized.contains_key(row["locale"].as_str().unwrap_or_default()))
    };
    let mut rows: Vec<Value> = stored.iter().filter(|row| !replaced(row)).cloned().collect();

    for (role, localized) in input {
        for (locale, items) in localized {
            rows.extend(items.iter().enumerate().map(|(position, item)| {
                json!({
                    "role": role,
                    "locale": locale,
                    "position": position,
                    "media_id": item.id,
                    "crop": item.crop,
                    "metadata": item.metadata,
                })
            }));
        }
    }
    rows.sort_by(|a, b| {
        let key = |row: &Value| {
            (
                row["role"].as_str().unwrap_or_default().to_owned(),
                row["locale"].as_str().unwrap_or_default().to_owned(),
                row["position"].as_i64().unwrap_or_default(),
            )
        };
        key(a).cmp(&key(b))
    });

    rows
}

const PREVIEW_MEDIA: &str = "editor-media.preview";

pub fn preview_media(record: &Record, rows: &[Value]) {
    context::add_hidden(PREVIEW_MEDIA, (record.id, rows.to_vec()));
}

pub async fn previewed_rows(record: &Record) -> laravel::Result<Option<Vec<Mediable>>> {
    let Some((_, rows)) =
        context::get_hidden::<(i64, Vec<Value>)>(PREVIEW_MEDIA).filter(|(record_id, _)| *record_id == record.id)
    else {
        return Ok(None);
    };
    let ids: Vec<i64> = rows.iter().filter_map(|row| row["media_id"].as_i64()).collect();
    let known: Vec<i64> = Media::query().filter(Media::id.is_in(ids)).pluck(Media::id).await?;
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let mut items = Vec::new();

    for row in &rows {
        let Some(media_id) = row["media_id"].as_i64().filter(|id| known.contains(id)) else {
            continue;
        };
        let mut item = Mediable {
            id: 0,
            media_id,
            mediable_type: Record::media_owner(),
            mediable_id: record.id,
            locale: text(&row["locale"]).unwrap_or_default(),
            role: text(&row["role"]),
            crop: Some(row["crop"].clone()).filter(Value::is_object),
            metadata: Some(row["metadata"].clone()).filter(Value::is_object),
            position: row["position"]
                .as_u64()
                .and_then(|position| u16::try_from(position).ok())
                .unwrap_or_default(),
            created_at: record.created_at,
            updated_at: record.updated_at,
            media: BelongsTo::default(),
            mediable: MorphTo::default(),
            __connection: Default::default(),
        };
        item.load(Mediable::media).await?;
        items.push(item);
    }

    Ok(Some(items))
}

pub async fn make_documents_private<C: HasMedia>(content: &C) -> laravel::Result<()> {
    let rows: Vec<Mediable> = content.mediable_rows().await?;
    let mut seen = Vec::new();

    for row in rows {
        let media: Media = (*row.media).clone();
        if media.r#type == "document" && !media.is_private && !seen.contains(&media.id) {
            seen.push(media.id);
            media_store::set_privacy(media, true).await?;
        }
    }

    Ok(())
}

pub fn version_rows(rows: &[Mediable]) -> Vec<Value> {
    let mut rows: Vec<Value> = rows
        .iter()
        .map(|row| json!([row.role, row.locale, row.position, row.media_id, row.crop, row.metadata]))
        .collect();
    rows.sort_by_key(Value::to_string);

    rows
}

pub fn stored_item(media: &Media, crop: Option<&Value>, metadata: Option<&Value>) -> Value {
    json!({
        "id": media.id,
        "type": media.r#type,
        "source": media.source,
        "filename": media.filename,
        "alt_text": media.alt_text,
        "mime_type": media.mime_type,
        "size": media.size,
        "width": media.width,
        "height": media.height,
        "duration": media.duration,
        "crop": clean_crop(crop).unwrap_or_else(|| json!({})),
        "metadata": clean_metadata(metadata).unwrap_or_else(|| json!({})),
    })
}

pub async fn stored_background(input: &Value) -> laravel::Result<Value> {
    let Some(id) = input.get("id").and_then(Value::as_i64) else {
        return Ok(Value::Null);
    };
    let Some(media) = Media::find(id).await?.filter(|media| media.r#type == "image") else {
        return Ok(Value::Null);
    };

    Ok(stored_item(&media, input.get("crop"), None))
}

pub async fn checked_image(
    errors: &mut InvalidInput,
    field: &str,
    missing: &str,
    input: Option<&Value>,
) -> laravel::Result<Value> {
    let Some(id) = input.and_then(|input| input.get("id")).and_then(Value::as_i64) else {
        return Ok(Value::Null);
    };

    if Media::find(id).await?.filter(|media| media.r#type == "image").is_none() {
        errors.add(field, localization::t(missing).await);

        return Ok(Value::Null);
    }

    stored_background(input.unwrap_or(&Value::Null)).await
}

pub async fn editor_background(stored: Option<&Value>) -> laravel::Result<Value> {
    let Some(stored) = stored.filter(|stored| stored.is_object()) else {
        return Ok(Value::Null);
    };
    let media = match stored.get("id").and_then(Value::as_i64) {
        Some(id) => Media::find(id).await?,
        None => match stored.get("source").and_then(Value::as_str) {
            Some(source) => Media::query().filter(Media::source.eq(source)).first().await?,
            None => None,
        },
    };

    Ok(media.map_or(Value::Null, |media| item_json(&media, stored.get("crop"), None)))
}
