use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::blocks::BlockType;
use crate::models::Media;
use crate::services::editor_media::{GALLERY_MAX, item_json, stored_item};

const IMAGE: &[&str] = &["image"];
const VIDEO: &[&str] = &["video"];
const AUDIO: &[&str] = &["audio"];
const DOCUMENT: &[&str] = &["document"];
const VISUAL: &[&str] = &["image", "video"];

struct Slot {
    pointer: String,
    kinds: &'static [&'static str],
    multiple: bool,
}

fn slot(pointer: &str, kinds: &'static [&'static str], multiple: bool) -> Slot {
    Slot {
        pointer: pointer.to_owned(),
        kinds,
        multiple,
    }
}

fn slots(block_type: BlockType, content: &Value) -> Vec<Slot> {
    let mut slots = match block_type {
        BlockType::Hero => vec![
            slot("/background/image", IMAGE, false),
            slot("/background/video", VIDEO, false),
        ],
        BlockType::TextImage | BlockType::Photo => vec![slot("/image", IMAGE, false)],
        BlockType::Gallery => vec![slot("/media", VISUAL, true)],
        BlockType::Video => vec![slot("/video", VIDEO, false), slot("/poster", IMAGE, false)],
        BlockType::Audio => vec![slot("/audio", AUDIO, false)],
        BlockType::Downloads => vec![slot("/files", DOCUMENT, true)],
        _ => Vec::new(),
    };

    let item_field = match block_type {
        BlockType::Testimonials => Some("avatar"),
        BlockType::Sponsors => Some("logo"),
        BlockType::FeatureCards => Some("image"),
        BlockType::Team => Some("photo"),
        _ => None,
    };
    if let Some(field) = item_field {
        let count = content.get("items").and_then(Value::as_array).map_or(0, Vec::len);
        slots.extend((0..count).map(|index| slot(&format!("/items/{index}/{field}"), IMAGE, false)));
    }

    slots
}

fn entries(value: &Value) -> Vec<&Map<String, Value>> {
    match value {
        Value::Object(item) => vec![item],
        Value::Array(items) => items.iter().filter_map(Value::as_object).collect(),
        _ => Vec::new(),
    }
}

#[derive(Default)]
struct Lookup {
    by_id: HashMap<i64, Media>,
    by_source: HashMap<String, Media>,
}

impl Lookup {
    async fn load<'a>(items: impl Iterator<Item = &'a Map<String, Value>>) -> laravel::Result<Self> {
        let (mut ids, mut sources) = (Vec::new(), Vec::new());
        for item in items {
            match (
                item.get("id").and_then(Value::as_i64),
                item.get("source").and_then(Value::as_str),
            ) {
                (Some(id), _) => ids.push(id),
                (None, Some(source)) if !source.is_empty() => sources.push(source.to_owned()),
                _ => {}
            }
        }

        let mut lookup = Self::default();
        if !ids.is_empty() {
            for media in Media::query().filter(Media::id.is_in(ids)).get().await? {
                lookup.by_id.insert(media.id, media);
            }
        }
        if !sources.is_empty() {
            for media in Media::query().filter(Media::source.is_in(sources)).get().await? {
                lookup.by_source.insert(media.source.clone(), media);
            }
        }

        Ok(lookup)
    }

    fn find(&self, item: &Map<String, Value>, kinds: &[&str]) -> Option<&Media> {
        let media = match item.get("id").and_then(Value::as_i64) {
            Some(id) => self.by_id.get(&id),
            None => item
                .get("source")
                .and_then(Value::as_str)
                .and_then(|source| self.by_source.get(source)),
        }?;

        kinds.contains(&media.r#type.as_str()).then_some(media)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unusable {
    pub reference: String,
    pub problem: String,
}

fn reference(item: &Value) -> String {
    let named = ["id", "source"].iter().find_map(|key| {
        item.get(*key)
            .filter(|value| !value.is_null())
            .map(|value| json!({ *key: value }))
    });

    named.unwrap_or_else(|| item.clone()).to_string()
}

pub async fn unusable(block_type: BlockType, content: &Value) -> laravel::Result<Vec<Unusable>> {
    let slots = slots(block_type, content);
    let given = |slot: &Slot| match content.pointer(&slot.pointer) {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items.iter().collect(),
        Some(item) => vec![item],
    };
    let lookup = Lookup::load(slots.iter().flat_map(given).filter_map(Value::as_object)).await?;
    let mut unusable = Vec::new();

    for slot in &slots {
        let field = slot.pointer[1..].replace('/', ".");
        let items = given(slot);

        if items.len() > GALLERY_MAX {
            unusable.push(Unusable {
                reference: field.clone(),
                problem: format!("{field}: use at most {GALLERY_MAX} files, not {}.", items.len()),
            });
        }
        for item in items {
            let found = item.as_object().and_then(|item| lookup.find(item, slot.kinds));
            if found.is_none() {
                let reference = reference(item);
                unusable.push(Unusable {
                    problem: format!(
                        "{field}: there is no {} {reference} in the media library.",
                        slot.kinds.join(" or ")
                    ),
                    reference,
                });
            }
        }
    }

    Ok(unusable)
}

async fn rewrite<'a>(
    contents: impl Iterator<Item = (BlockType, &'a mut Value)>,
    build: impl Fn(&Media, &Map<String, Value>) -> Value,
) -> laravel::Result<()> {
    let contents: Vec<(BlockType, &mut Value)> = contents.collect();
    let lookup = Lookup::load(contents.iter().flat_map(|(block_type, content)| {
        slots(*block_type, content)
            .into_iter()
            .filter_map(|slot| content.pointer(&slot.pointer))
            .flat_map(entries)
            .collect::<Vec<_>>()
    }))
    .await?;

    for (block_type, content) in contents {
        for slot in slots(block_type, content) {
            let Some(value) = content.pointer_mut(&slot.pointer) else {
                continue;
            };
            let items: Vec<Value> = entries(value)
                .into_iter()
                .filter_map(|item| lookup.find(item, slot.kinds).map(|media| build(media, item)))
                .collect();

            *value = if slot.multiple {
                Value::Array(items.into_iter().take(GALLERY_MAX).collect())
            } else {
                items.into_iter().next().unwrap_or(Value::Null)
            };
        }
    }

    Ok(())
}

pub async fn store_block_media<'a>(contents: impl Iterator<Item = (BlockType, &'a mut Value)>) -> laravel::Result<()> {
    rewrite(contents, |media, item| {
        stored_item(media, item.get("crop"), item.get("metadata"))
    })
    .await
}

pub async fn editor_block_media<'a>(contents: impl Iterator<Item = (BlockType, &'a mut Value)>) -> laravel::Result<()> {
    rewrite(contents, |media, item| {
        item_json(media, item.get("crop"), item.get("metadata"))
    })
    .await
}
