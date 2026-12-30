use laravel::str::Str;
use serde_json::Value;

use crate::localization;
use crate::models::behaviours::{media_in, strip_tags};
use crate::models::{
    Field, FieldType, HasMedia, HasPublishing, HasSlugs, HasTranslations, Mediable, Record, RecordType, field_key,
    field_type, is_translatable,
};

pub const PRICE_FIELD: &str = "current_price";

pub const DURATION_FIELD: &str = "duration_minutes";

impl Record {
    pub fn field_value(&self, key: &str, translatable: bool) -> Option<Value> {
        let value = self.data.as_ref()?.get(key)?;

        if !translatable {
            return Some(value.clone());
        }

        localization::text_or_default(value, &localization::current_locale()).cloned()
    }

    pub async fn field_text_or(&self, key: &str, attribute: &str) -> laravel::Result<Option<String>> {
        let locale = localization::current_locale();
        let texts = self.data.as_ref().and_then(|data| data.get(key));
        let own = |value: &Value| {
            value
                .as_str()
                .filter(|text| !strip_tags(text).trim().is_empty())
                .map(str::to_owned)
        };

        if let Some(text) = texts
            .and_then(|texts| localization::text_in(texts, &locale))
            .and_then(own)
        {
            return Ok(Some(text));
        }

        let Some(text) = texts
            .and_then(|texts| localization::text_or_default(texts, &locale))
            .and_then(own)
        else {
            return Ok(None);
        };
        let translated = self
            .translations_for(attribute)
            .await?
            .get(&locale)
            .is_some_and(|body| !body.trim().is_empty());

        Ok((!translated).then_some(text))
    }

    pub async fn display_heading(&self) -> laravel::Result<String> {
        match self.field_text_or("heading", "title").await? {
            Some(heading) => Ok(heading),
            None => self.translation("title").await,
        }
    }

    pub async fn display_excerpt(&self, limit: usize) -> laravel::Result<String> {
        let source = match self.field_text_or("overview", "description").await? {
            Some(overview) => overview,
            None => self.translation("description").await?,
        };

        Ok(strip_tags(&source).squish().limit(limit))
    }

    pub async fn url(&self, record_type: &RecordType) -> laravel::Result<String> {
        let slug = self.slug().await?;

        Ok(localization::url(&format!("/{}/{slug}", record_type.slug_prefix)).await)
    }

    pub async fn field_media(&self, key: &str, translatable: bool) -> laravel::Result<Vec<Mediable>> {
        Ok(field_media_in(self.mediable_rows().await?, key, translatable))
    }

    pub async fn linked_records(&self, field: &Field, published_only: bool) -> laravel::Result<Vec<Record>> {
        let ids = self.linked_ids(field);
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let type_key = field.get("record_type").and_then(Value::as_str).unwrap_or_default();
        let mut types = RecordType::query().filter(RecordType::key.eq(type_key));
        if published_only {
            types = types.filter(RecordType::admin_only.eq(false));
        }
        let type_ids: Vec<i64> = types
            .get()
            .await?
            .into_iter()
            .map(|record_type| record_type.id)
            .collect();
        if type_ids.is_empty() {
            return Ok(Vec::new());
        }

        let mut condition = Record::id.is_in(ids.clone()) & Record::record_type_id.is_in(type_ids);
        if published_only {
            condition &= Record::published_in_locale(None).await?;
        }
        let mut records = Record::query().filter(condition).get().await?;
        records.sort_by_key(|record| ids.iter().position(|id| *id == record.id));

        Ok(records)
    }

    pub async fn has_field_content(&self, field: &Field) -> laravel::Result<bool> {
        let key = field_key(field);
        let translatable = is_translatable(field);
        let kind = field_type(field);

        if key == "heading" {
            return Ok(true);
        }

        if key == PRICE_FIELD {
            return Ok(self.field_value(&key, false).as_ref().is_some_and(is_numeric)
                || self
                    .field_value("sold", false)
                    .as_ref()
                    .is_some_and(crate::models::behaviours::truthy)
                || self.stock == Some(0));
        }

        if kind.is_some_and(FieldType::is_media) {
            return Ok(!self.field_media(&key, translatable).await?.is_empty());
        }

        if kind == Some(FieldType::Relationship) {
            return Ok(!self.linked_records(field, true).await?.is_empty());
        }

        let has_text = match self.field_value(&key, translatable) {
            Some(Value::Array(items)) => {
                return Ok(items
                    .iter()
                    .any(|item| item.as_str().is_some_and(|text| !text.trim().is_empty())));
            }
            Some(Value::Object(items)) => {
                return Ok(items
                    .values()
                    .any(|item| item.as_str().is_some_and(|text| !text.trim().is_empty())));
            }
            Some(Value::Bool(_)) => return Ok(true),
            Some(Value::String(text)) => !strip_tags(&text).trim().is_empty(),
            Some(Value::Number(_)) => true,
            _ => false,
        };

        Ok(has_text || (key == "overview" && !self.translation("description").await?.trim().is_empty()))
    }

    pub async fn primary_image(&self, record_type: &RecordType) -> laravel::Result<Option<Mediable>> {
        let rows = self.mediable_rows().await?;

        for field in record_type.field_list() {
            if !field_type(&field).is_some_and(|kind| kind.accepts_media().contains(&"image")) {
                continue;
            }

            if let Some(item) = field_media_in(rows.clone(), &field_key(&field), is_translatable(&field))
                .into_iter()
                .find(|item| item.media.r#type == "image")
            {
                return Ok(Some(item));
            }
        }

        Ok(None)
    }

    pub fn linked_ids(&self, field: &Field) -> Vec<i64> {
        let stored = self.data.as_ref().and_then(|data| data.get(field_key(field)));
        let items = match stored {
            Some(Value::Array(items)) => items.clone(),
            Some(Value::Object(items)) => items.values().cloned().collect(),
            _ => Vec::new(),
        };

        items
            .iter()
            .map(|item| match item {
                Value::Number(number) => number
                    .as_i64()
                    .unwrap_or_else(|| number.as_f64().map_or(0, |number| number as i64)),
                Value::String(text) => text.trim().parse().unwrap_or(0),
                Value::Bool(true) => 1,
                _ => 0,
            })
            .filter(|id| *id != 0)
            .collect()
    }
}

pub fn field_media_in(rows: Vec<Mediable>, key: &str, translatable: bool) -> Vec<Mediable> {
    let locale = if translatable {
        localization::current_locale()
    } else {
        localization::default_locale()
    };
    let shown = rows
        .into_iter()
        .filter(|item| !item.media.is_private && item.role.as_deref() == Some(key))
        .collect();
    let mut items = media_in(shown, &locale);
    items.sort_by_key(|item| item.position);

    items
}

pub fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Number(_) => true,
        Value::String(text) => {
            let trimmed = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
            let trimmed = trimmed.trim_end_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
            !trimmed.is_empty() && !trimmed.starts_with(['x', 'X']) && trimmed.parse::<f64>().is_ok_and(f64::is_finite)
        }
        _ => false,
    }
}
