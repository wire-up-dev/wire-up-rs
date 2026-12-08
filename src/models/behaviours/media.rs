use laravel::db::Condition;
use laravel::model::create;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::localization;
use crate::models::Mediable;
use crate::models::behaviours::{Content, truthy};

#[derive(Clone, Debug, Deserialize)]
pub struct MediaItemInput {
    pub id: i64,
    #[serde(default)]
    pub crop: Option<Value>,
    #[serde(default)]
    pub metadata: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageRequest {
    pub source: String,
    pub options: String,
}

impl ImageRequest {
    pub fn url(&self) -> String {
        format!("/img/{}/{}", self.options, self.source.replace(' ', "%20"))
    }
}

pub fn image_format_for(path: &str) -> &'static str {
    let extension = path
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_lowercase())
        .unwrap_or_default();

    if ["jpg", "jpeg", "png", "webp"].contains(&extension.as_str()) {
        "webp"
    } else {
        "jpg"
    }
}

const CROP_DEFAULTS: [(&str, i64); 7] = [
    ("crop_w", 1200),
    ("crop_h", 800),
    ("crop_x", 0),
    ("crop_y", 0),
    ("w", 1200),
    ("h", 800),
    ("q", 80),
];

pub fn crop_string(crop: Option<&Value>, params: &Map<String, Value>) -> String {
    let overrides = crop.and_then(Value::as_object).into_iter().chain([params]).flatten();
    let mut values = CROP_DEFAULTS
        .iter()
        .map(|(key, value)| ((*key).to_owned(), json!(value)))
        .chain([("fm".to_owned(), json!("jpg"))])
        .collect::<Map<String, Value>>();

    for (key, value) in overrides {
        if values.contains_key(key) {
            values.insert(key.clone(), value.clone());
        }
    }

    let number = |key: &str| values.get(key).and_then(number_of).unwrap_or_default();
    let format = values.get("fm").and_then(Value::as_str).unwrap_or("jpg");

    format!(
        "w={},h={},crop={}-{}-{}-{},q={},fm={format}",
        number("w"),
        number("h"),
        number("crop_w"),
        number("crop_h"),
        number("crop_x"),
        number("crop_y"),
        number("q"),
    )
}

fn number_of(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|float| float as i64)),
        Value::String(text) => text.trim().parse::<f64>().ok().map(|float| float as i64),
        Value::Bool(flag) => Some(i64::from(*flag)),
        _ => None,
    }
}

fn has_crop(mediable: &Mediable, crop: &str) -> bool {
    mediable
        .crop
        .as_ref()
        .and_then(|crops| crops.get(crop))
        .is_some_and(truthy)
}

fn pivot_value(value: Option<&Value>) -> Option<Value> {
    value
        .filter(|value| match value {
            Value::Object(map) => !map.is_empty(),
            Value::Array(items) => !items.is_empty(),
            _ => false,
        })
        .cloned()
}

pub trait HasMedia: Content {
    fn mediable_owner(&self) -> Condition {
        Mediable::mediable_type.eq(Self::media_owner()) & Mediable::mediable_id.eq(self.key())
    }

    fn mediable_rows(&self) -> impl Future<Output = laravel::Result<Vec<Mediable>>> + Send {
        Mediable::query()
            .filter(self.mediable_owner())
            .with(Mediable::media)
            .order_by(Mediable::position)
            .order_by(Mediable::created_at.desc())
            .get()
    }

    fn all_media(&self, media_type: &str, role: &str) -> impl Future<Output = laravel::Result<Vec<Mediable>>> + Send {
        async move {
            let locale = localization::current_locale();

            Ok(self
                .mediable_rows()
                .await?
                .into_iter()
                .filter(|item| {
                    item.media.r#type == media_type && item.role.as_deref() == Some(role) && item.locale == locale
                })
                .collect())
        }
    }

    fn first_media(
        &self,
        media_type: &str,
        role: &str,
    ) -> impl Future<Output = laravel::Result<Option<Mediable>>> + Send {
        async move { Ok(self.all_media(media_type, role).await?.into_iter().next()) }
    }

    fn find_image(&self, role: &str, crop: &str) -> impl Future<Output = laravel::Result<Option<Mediable>>> + Send {
        async move {
            Ok(self
                .all_media("image", role)
                .await?
                .into_iter()
                .find(|item| has_crop(item, crop)))
        }
    }

    fn has_image(&self, role: &str, crop: &str) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move { Ok(self.find_image(role, crop).await?.is_some()) }
    }

    fn image(
        &self,
        role: &str,
        crop: &str,
        params: &Map<String, Value>,
    ) -> impl Future<Output = laravel::Result<Option<ImageRequest>>> + Send {
        async move {
            Ok(self
                .find_image(role, crop)
                .await?
                .map(|item| image_request(&item, crop, params)))
        }
    }

    fn images(
        &self,
        role: &str,
        crop: &str,
        params: &Map<String, Value>,
    ) -> impl Future<Output = laravel::Result<Vec<ImageRequest>>> + Send {
        async move {
            Ok(self
                .all_media("image", role)
                .await?
                .iter()
                .filter(|item| has_crop(item, crop))
                .map(|item| image_request(item, crop, params))
                .collect())
        }
    }

    fn image_alt_text(&self, role: &str) -> impl Future<Output = laravel::Result<String>> + Send {
        async move {
            Ok(self
                .find_image(role, "default")
                .await?
                .and_then(|item| item.media.alt_text.clone())
                .unwrap_or_default())
        }
    }

    fn image_caption(&self, role: &str) -> impl Future<Output = laravel::Result<String>> + Send {
        async move {
            Ok(self
                .find_image(role, "default")
                .await?
                .and_then(|item| item.metadata)
                .and_then(|metadata| metadata.get("caption").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_default())
        }
    }

    fn sync_media_for_role(
        &self,
        role: &str,
        locale: &str,
        items: &[MediaItemInput],
    ) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            Mediable::query()
                .filter(self.mediable_owner() & Mediable::role.eq(role) & Mediable::locale.eq(locale))
                .delete()
                .await?;

            for (position, item) in items.iter().enumerate() {
                create!(Mediable {
                    media_id: item.id,
                    mediable_type: Self::media_owner(),
                    mediable_id: self.key(),
                    role,
                    locale,
                    position: u16::try_from(position).unwrap_or(u16::MAX),
                    crop: pivot_value(item.crop.as_ref()),
                    metadata: pivot_value(item.metadata.as_ref()),
                })
                .await?;
            }

            Ok(())
        }
    }

    fn detach_media(&self) -> impl Future<Output = laravel::Result<u64>> + Send {
        Mediable::query().filter(self.mediable_owner()).delete()
    }
}

fn image_request(item: &Mediable, crop: &str, params: &Map<String, Value>) -> ImageRequest {
    ImageRequest {
        source: item.media.source.clone(),
        options: crop_string(item.crop.as_ref().and_then(|crops| crops.get(crop)), params),
    }
}
