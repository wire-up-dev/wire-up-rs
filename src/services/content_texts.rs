use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::localization;
use crate::models::behaviours::BlockInput;
use crate::models::{Block, Locale, Translation};
use crate::services::content_saving::ContentChanges;

pub struct Languages {
    pub active: Vec<String>,
    pub known: Vec<String>,
    pub default: String,
}

impl Languages {
    pub async fn load() -> laravel::Result<Self> {
        Ok(Self {
            active: localization::active_locale_codes().await?,
            known: Locale::query().pluck(Locale::code).await?,
            default: localization::default_locale(),
        })
    }

    fn texts(&self, node: &Map<String, Value>) -> Option<BTreeMap<String, String>> {
        if node.is_empty() {
            return None;
        }

        node.iter()
            .map(|(code, text)| {
                let text = text.as_str().filter(|_| self.known.contains(code))?;

                Some((code.clone(), text.to_owned()))
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot {
    Attribute(&'static str),
    Block(i64, String),
    Data(String),
}

#[derive(Clone, Debug)]
pub struct Place {
    pub spot: Spot,
    pub key: String,
    pub texts: BTreeMap<String, String>,
    pub translatable: bool,
}

fn pointer(path: &[String]) -> String {
    path.iter()
        .map(|segment| format!("/{}", segment.replace('~', "~0").replace('/', "~1")))
        .collect()
}

fn walk(
    node: &Value,
    path: &mut Vec<String>,
    languages: &Languages,
    out: &mut Vec<(Vec<String>, BTreeMap<String, String>)>,
) {
    let children: Vec<(String, &Value)> = match node {
        Value::Object(map) => {
            if let Some(texts) = languages.texts(map) {
                out.push((path.clone(), texts));
                return;
            }
            map.iter().map(|(key, child)| (key.clone(), child)).collect()
        }
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, child)| (index.to_string(), child))
            .collect(),
        _ => return,
    };

    for (segment, child) in children {
        path.push(segment);
        walk(child, path, languages, out);
        path.pop();
    }
}

fn walked(node: &Value, mut start: Vec<String>, languages: &Languages) -> Vec<(Vec<String>, BTreeMap<String, String>)> {
    let mut out = Vec::new();
    walk(node, &mut start, languages, &mut out);

    out
}

pub fn places(
    texts: &[Translation],
    blocks: &[Block],
    data: Option<&Value>,
    fields: &[String],
    languages: &Languages,
) -> Vec<Place> {
    let mut places = Vec::new();

    for attribute in ["title", "description"] {
        places.push(Place {
            spot: Spot::Attribute(attribute),
            key: attribute.to_owned(),
            texts: texts
                .iter()
                .filter(|row| row.key == attribute)
                .map(|row| (row.locale.clone(), row.body.clone().unwrap_or_default()))
                .collect(),
            translatable: true,
        });
    }

    for block in blocks {
        for (path, texts) in walked(block.content.as_ref().unwrap_or(&Value::Null), Vec::new(), languages) {
            places.push(Place {
                spot: Spot::Block(block.id, pointer(&path)),
                key: format!("blocks.{}.{}", block.id, path.join(".")),
                texts,
                translatable: true,
            });
        }
    }

    for field in fields {
        let value = data.and_then(|data| data.get(field)).unwrap_or(&Value::Null);
        let found = match value.as_str() {
            Some(text) => vec![(
                vec![field.clone()],
                BTreeMap::from([(languages.default.clone(), text.to_owned())]),
            )],
            None => walked(value, vec![field.clone()], languages),
        };
        for (path, texts) in found {
            places.push(Place {
                spot: Spot::Data(pointer(&path)),
                key: format!("data.{}", path.join(".")),
                texts,
                translatable: !value.is_string(),
            });
        }
    }

    places
}

fn put(node: &mut Value, pointer: &str, place: &Place, locale: &str, text: String) {
    let mut nothing = Value::Null;
    let target = node.pointer_mut(pointer).unwrap_or(&mut nothing);

    if place.translatable {
        target[locale] = Value::String(text);
    } else {
        *target = Value::String(text);
    }
}

pub struct Rewrite<'a> {
    blocks: &'a [Block],
    data: Option<Value>,
    changed_blocks: BTreeMap<i64, Value>,
    changed_data: bool,
    changes: ContentChanges,
}

impl<'a> Rewrite<'a> {
    pub fn new(blocks: &'a [Block], data: Option<Value>) -> Self {
        Self {
            blocks,
            data,
            changed_blocks: BTreeMap::new(),
            changed_data: false,
            changes: ContentChanges::default(),
        }
    }

    pub fn set(&mut self, place: &Place, locale: &str, text: String) {
        match &place.spot {
            Spot::Attribute(attribute) => {
                self.changes
                    .texts
                    .entry((*attribute).to_owned())
                    .or_default()
                    .insert(locale.to_owned(), text);
            }
            Spot::Block(id, pointer) => {
                let blocks = self.blocks;
                let content = self.changed_blocks.entry(*id).or_insert_with(|| {
                    blocks
                        .iter()
                        .find(|block| block.id == *id)
                        .and_then(|block| block.content.clone())
                        .unwrap_or_default()
                });
                put(content, pointer, place, locale, text);
            }
            Spot::Data(pointer) => {
                put(self.data.get_or_insert_default(), pointer, place, locale, text);
                self.changed_data = true;
            }
        }
    }

    pub fn into_changes(mut self) -> ContentChanges {
        let fields = |content: Option<Value>| {
            content
                .and_then(|content| content.as_object().cloned())
                .unwrap_or_default()
        };

        if !self.changed_blocks.is_empty() {
            let inputs = self.blocks.iter().map(|block| BlockInput {
                id: Some(block.id),
                r#type: block.r#type.clone(),
                content: fields(self.changed_blocks.remove(&block.id).or_else(|| block.content.clone())),
            });
            self.changes.blocks = Some(inputs.collect());
        }
        if self.changed_data {
            self.changes.data = Some(fields(self.data));
        }

        self.changes
    }
}
