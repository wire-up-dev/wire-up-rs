use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use serde_json::{Value, json};

use crate::localization;
use crate::models::{Block, RecordType, field_key};
use crate::services::content_saving;
use crate::services::content_search::{Searchable, refusal};
use crate::services::content_texts::{self, Languages, Place, Rewrite};
use crate::services::text_slug;

const SHORTEST_ADDRESS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ContentString {
    pub key: String,
    pub source: String,
    pub current: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Translated {
    pub applied: usize,
    pub unknown: Vec<String>,
    pub published: bool,
    pub remaining: usize,
    pub has_draft: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Saved(Translated),
    Refused(String),
}

struct Source {
    blocks: Vec<Block>,
    data: Option<Value>,
    places: Vec<Place>,
    default: String,
}

impl Source {
    async fn of<C: Searchable>(content: &C) -> laravel::Result<Self> {
        let languages = Languages::load().await?;
        let fields: Vec<String> = match content.record_type_id() {
            Some(id) => {
                let record_type = RecordType::query().find_or_fail(id).await?;
                record_type.field_list().iter().map(field_key).collect()
            }
            None => Vec::new(),
        };
        let texts = content.translation_rows().await?;
        let blocks = content.block_rows().await?;
        let data = content.revision_data();
        let mut places = content_texts::places(&texts, &blocks, data.as_ref(), &fields, &languages);
        places.retain(|place| {
            place.translatable && place.texts.get(&languages.default).is_some_and(|text| !text.is_empty())
        });

        Ok(Self {
            blocks,
            data,
            places,
            default: languages.default,
        })
    }

    fn strings(&self, locale: &str) -> Vec<ContentString> {
        self.places
            .iter()
            .map(|place| ContentString {
                key: place.key.clone(),
                source: place.texts.get(&self.default).cloned().unwrap_or_default(),
                current: place.texts.get(locale).cloned().unwrap_or_default(),
            })
            .collect()
    }
}

pub async fn target_locales() -> laravel::Result<Vec<String>> {
    let default = localization::default_locale();
    let mut locales = localization::active_locale_codes().await?;
    locales.retain(|locale| *locale != default);

    Ok(locales)
}

pub async fn strings<C: Searchable>(content: &C, locale: &str) -> laravel::Result<Vec<ContentString>> {
    Ok(Source::of(content).await?.strings(locale))
}

async fn new_address<C: Searchable>(content: &C, locale: &str, title: &str) -> laravel::Result<Option<String>> {
    let addresses = content.slugs_array().await?;
    let default = addresses.get(&localization::default_locale());
    let current = addresses.get(locale).filter(|address| !address.is_empty());
    let in_use = content.published_locales().iter().any(|published| published == locale);
    if current.is_some() && (in_use || current != default) {
        return Ok(None);
    }
    let usable = |address: &String| address.chars().count() >= SHORTEST_ADDRESS;

    Ok(Some(
        Some(text_slug::slug(title))
            .filter(usable)
            .or_else(|| default.cloned().filter(usable))
            .unwrap_or_else(|| format!("{}-{}", C::SUBJECT, content.key())),
    ))
}

pub async fn translate<C: Searchable>(
    content: &mut C,
    locale: &str,
    translations: &BTreeMap<String, String>,
) -> laravel::Result<Outcome> {
    let source = Source::of(content).await?;
    let places: HashMap<&str, &Place> = source.places.iter().map(|place| (place.key.as_str(), place)).collect();
    let mut rewrite = Rewrite::new(&source.blocks, source.data.clone());
    let mut unknown = Vec::new();

    for (key, text) in translations {
        match places.get(key.as_str()) {
            Some(place) => rewrite.set(place, locale, text.trim().to_owned()),
            None => unknown.push(key.clone()),
        }
    }

    let applied = translations.len() - unknown.len();
    let mut changes = rewrite.into_changes();
    let mut published = content.published_locales();
    let title = changes
        .texts
        .get("title")
        .and_then(|titles| titles.get(locale))
        .cloned();

    if let Some(title) = title.filter(|title| !title.is_empty()) {
        if !published.iter().any(|published| published == locale) {
            published.push(locale.to_owned());
        }
        if let Some(address) = new_address(content, locale, &title).await? {
            changes.slugs.insert(locale.to_owned(), address);
        }
        let mut metadata = content.metadata().cloned().unwrap_or_else(|| json!({}));
        metadata["published_locales"] = json!(published);
        changes.metadata = Some(metadata);
    }

    if let Some(reason) = refusal(content, &changes.texts, &published).await {
        return Ok(Outcome::Refused(reason));
    }
    if applied > 0 {
        content_saving::save(content, changes).await?;
    }

    let remaining = strings(content, locale)
        .await?
        .iter()
        .filter(|string| string.current.is_empty())
        .count();

    Ok(Outcome::Saved(Translated {
        applied,
        unknown,
        published: published.iter().any(|published| published == locale),
        remaining,
        has_draft: content.draft_row().await?.is_some(),
    }))
}
