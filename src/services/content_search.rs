use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use laravel::db::Builder;
use laravel::str::Str;
use laravel::stream::TryStreamExt;
use laravel::validation::InvalidInput;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::localization;
use crate::models::behaviours::{BlockInput, Content, html_to_text};
use crate::models::{Block, FieldType, HasSlugs, Locale, Page, Record, RecordType, Translation, field_key, field_type};
use crate::services::content_actions::ManagedContent;
use crate::services::content_editor::{check_description, check_title};
use crate::services::content_saving::{self, ContentChanges};
use crate::services::redirects::Movable;

const BATCH: u64 = 100;
const EXCERPT_LEAD: usize = 50;
const EXCERPT_LENGTH: usize = 120;
const LONGEST_ENTITY: usize = 32;

#[derive(Clone, Debug, Default)]
pub struct Query {
    pub find: String,
    pub ignore_case: bool,
    pub locale: Option<String>,
    pub pages: Option<Vec<i64>>,
    pub records: Option<Vec<i64>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Item {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub id: i64,
    pub title: String,
    pub url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Hit {
    pub key: String,
    pub locale: String,
    pub count: usize,
    pub excerpt: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Found {
    #[serde(flatten)]
    pub item: Item,
    pub hits: Vec<Hit>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SearchResults {
    pub matches: usize,
    pub places: usize,
    pub results: Vec<Found>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Replaced {
    #[serde(flatten)]
    pub item: Item,
    pub replacements: usize,
    pub has_draft: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Refused {
    #[serde(flatten)]
    pub item: Item,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Replacements {
    pub replaced: usize,
    pub changed: Vec<Replaced>,
    pub refused: Vec<Refused>,
}

pub trait Searchable: ManagedContent + Movable {
    fn record_type_id(&self) -> Option<i64> {
        None
    }

    fn public_url(&self) -> impl Future<Output = laravel::Result<Option<String>>> + Send;
}

impl Searchable for Page {
    async fn public_url(&self) -> laravel::Result<Option<String>> {
        if !self.has_own_address().await? {
            return Ok(Some(localization::url("/").await));
        }
        let slug = self.slug().await?;

        Ok(if slug.is_empty() {
            None
        } else {
            Some(localization::url(&format!("/{slug}")).await)
        })
    }
}

impl Searchable for Record {
    fn record_type_id(&self) -> Option<i64> {
        Some(self.record_type_id)
    }

    async fn public_url(&self) -> laravel::Result<Option<String>> {
        if !self.has_own_address().await? || self.slug().await?.is_empty() {
            return Ok(None);
        }
        let record_type = RecordType::query().find_or_fail(self.record_type_id).await?;

        Ok(Some(self.url(&record_type).await?))
    }
}

enum Spot {
    Text(String),
    Block(i64, String),
    Data(String),
}

struct Place {
    spot: Spot,
    key: String,
    locale: String,
    text: String,
}

struct Languages {
    active: Vec<String>,
    known: Vec<String>,
    default: String,
}

impl Languages {
    async fn load() -> laravel::Result<Self> {
        Ok(Self {
            active: localization::active_locale_codes().await?,
            known: Locale::query().pluck(Locale::code).await?,
            default: localization::default_locale(),
        })
    }

    fn texts<'a>(&self, node: &'a Map<String, Value>) -> Option<Vec<(&'a String, &'a str)>> {
        if node.is_empty() {
            return None;
        }

        node.iter()
            .map(|(code, text)| Some((code, text.as_str().filter(|_| self.known.contains(code))?)))
            .collect()
    }
}

struct Loaded<T> {
    content: T,
    texts: Vec<Translation>,
    blocks: Vec<Block>,
}

fn pointer(path: &[String], locale: Option<&String>) -> String {
    path.iter()
        .chain(locale)
        .map(|segment| format!("/{}", segment.replace('~', "~0").replace('/', "~1")))
        .collect()
}

fn walk(node: &Value, path: &mut Vec<String>, languages: &Languages, out: &mut Vec<(Vec<String>, String, String)>) {
    match node {
        Value::Object(map) => {
            if let Some(texts) = languages.texts(map) {
                for (code, text) in texts {
                    if !text.is_empty() && languages.active.contains(code) {
                        out.push((path.clone(), code.clone(), text.to_owned()));
                    }
                }
            } else {
                for (key, child) in map {
                    path.push(key.clone());
                    walk(child, path, languages, out);
                    path.pop();
                }
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                path.push(index.to_string());
                walk(child, path, languages, out);
                path.pop();
            }
        }
        _ => {}
    }
}

fn walked(node: &Value, start: Vec<String>, languages: &Languages) -> Vec<(Vec<String>, String, String)> {
    let mut out = Vec::new();
    walk(node, &mut start.clone(), languages, &mut out);

    out
}

fn text_fields(record_type: &RecordType) -> Vec<String> {
    record_type
        .field_list()
        .iter()
        .filter(|field| {
            matches!(
                field_type(field),
                Some(FieldType::Text | FieldType::Textarea | FieldType::RichText)
            )
        })
        .map(field_key)
        .collect()
}

fn places<T: Searchable>(loaded: &Loaded<T>, fields: &[String], languages: &Languages) -> Vec<Place> {
    let mut places = Vec::new();

    for attribute in ["title", "description"] {
        for row in &loaded.texts {
            let text = row.body.clone().unwrap_or_default();
            if row.key == attribute && !text.is_empty() && languages.active.contains(&row.locale) {
                places.push(Place {
                    spot: Spot::Text(attribute.to_owned()),
                    key: attribute.to_owned(),
                    locale: row.locale.clone(),
                    text,
                });
            }
        }
    }

    for block in &loaded.blocks {
        for (path, locale, text) in walked(block.content.as_ref().unwrap_or(&Value::Null), Vec::new(), languages) {
            places.push(Place {
                key: format!("blocks.{}.{}", block.id, path.join(".")),
                spot: Spot::Block(block.id, pointer(&path, Some(&locale))),
                locale,
                text,
            });
        }
    }

    let data = loaded.content.revision_data().unwrap_or(Value::Null);
    for field in fields {
        if let Some(text) = data[field.as_str()].as_str().filter(|text| !text.is_empty()) {
            places.push(Place {
                spot: Spot::Data(pointer(std::slice::from_ref(field), None)),
                key: format!("data.{field}"),
                locale: languages.default.clone(),
                text: text.to_owned(),
            });
        }
        for (path, locale, text) in walked(&data[field.as_str()], vec![field.clone()], languages) {
            places.push(Place {
                key: format!("data.{}", path.join(".")),
                spot: Spot::Data(pointer(&path, Some(&locale))),
                locale,
                text,
            });
        }
    }

    places
}

fn entity_length(text: &str) -> Option<usize> {
    let name = text.strip_prefix('&')?;
    let end = name.find(';').filter(|end| (1..LONGEST_ENTITY).contains(end))?;

    name[..end]
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'#')
        .then_some(end + 2)
}

fn splits_entity(text: &str, end: usize) -> bool {
    text[..end]
        .rfind('&')
        .and_then(|start| entity_length(&text[start..]).map(|length| start + length > end))
        .unwrap_or(false)
}

fn match_length(text: &str, find: &str, ignore_case: bool) -> Option<usize> {
    if !ignore_case {
        return text.starts_with(find).then_some(find.len());
    }

    let mut wanted = find.chars().flat_map(char::to_lowercase).peekable();

    for (index, character) in text.char_indices() {
        if wanted.peek().is_none() {
            return Some(index);
        }
        for lower in character.to_lowercase() {
            if wanted.next() != Some(lower) {
                return None;
            }
        }
    }

    wanted.peek().is_none().then_some(text.len())
}

fn visible_parts(text: &str) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let mut start = 0;

    while let Some(open) = text[start..].find('<').map(|open| start + open) {
        let Some(close) = text[open..].find('>').map(|close| open + close + 1) else {
            break;
        };
        parts.push(start..open);
        start = close;
    }
    parts.push(start..text.len());

    parts
}

fn matches_in(text: &str, find: &str, ignore_case: bool) -> Vec<Range<usize>> {
    let parts = visible_parts(text);
    let html = parts.len() > 1;
    let mut needles = vec![find.to_owned()];
    if html && find.contains(['&', '<', '>']) {
        needles.insert(0, find.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"));
    }
    let mut found = Vec::new();

    for part in parts {
        let visible = &text[part.clone()];
        let mut position = 0;

        while let Some(character) = visible[position..].chars().next() {
            let rest = &visible[position..];
            let length = needles
                .iter()
                .filter_map(|needle| match_length(rest, needle, ignore_case))
                .find(|length| *length > 0 && !(html && splits_entity(visible, position + length)));

            position += match length {
                Some(length) => {
                    found.push(part.start + position..part.start + position + length);
                    length
                }
                None if html => entity_length(rest).unwrap_or(character.len_utf8()),
                None => character.len_utf8(),
            };
        }
    }

    found
}

pub fn count(text: &str, find: &str, ignore_case: bool) -> usize {
    matches_in(text, find, ignore_case).len()
}

pub fn replace_text(text: &str, find: &str, replacement: &str, ignore_case: bool) -> String {
    let mut replaced = String::with_capacity(text.len());
    let mut kept = 0;

    for range in matches_in(text, find, ignore_case) {
        replaced.push_str(&text[kept..range.start]);
        replaced.push_str(replacement);
        kept = range.end;
    }
    replaced.push_str(&text[kept..]);

    replaced
}

fn excerpt(text: &str, query: &Query) -> String {
    let plain = html_to_text(text);
    let position = plain
        .char_indices()
        .position(|(index, _)| match_length(&plain[index..], &query.find, query.ignore_case).is_some())
        .unwrap_or_default();
    let start = position.saturating_sub(EXCERPT_LEAD);
    let shown: String = plain.chars().skip(start).collect();
    let shown = shown.limit(EXCERPT_LENGTH + query.find.chars().count());

    if start > 0 { format!("…{shown}") } else { shown }
}

async fn load<T: Searchable>(rows: Vec<T>) -> laravel::Result<Vec<Loaded<T>>> {
    let ids: Vec<i64> = rows.iter().map(Content::key).collect();
    let mut texts: HashMap<i64, Vec<Translation>> = HashMap::new();
    for row in Translation::query()
        .filter(Translation::translatable_type.eq(T::translatable()) & Translation::translatable_id.is_in(ids.clone()))
        .order_by(Translation::id)
        .get()
        .await?
    {
        texts.entry(row.translatable_id).or_default().push(row);
    }
    let mut blocks: HashMap<i64, Vec<Block>> = HashMap::new();
    for block in Block::query()
        .filter(Block::blockable_type.eq(T::blockable()) & Block::blockable_id.is_in(ids))
        .order_by(Block::position)
        .order_by(Block::id)
        .get()
        .await?
    {
        blocks.entry(block.blockable_id).or_default().push(block);
    }

    Ok(rows
        .into_iter()
        .map(|content| Loaded {
            texts: texts.remove(&content.key()).unwrap_or_default(),
            blocks: blocks.remove(&content.key()).unwrap_or_default(),
            content,
        })
        .collect())
}

async fn item<T: Searchable>(content: &T) -> laravel::Result<Item> {
    Ok(Item {
        kind: T::SUBJECT,
        id: content.key(),
        title: content.translation("title").await?,
        url: content.public_url().await?,
    })
}

struct Scan<'a> {
    query: &'a Query,
    languages: Languages,
    fields: HashMap<i64, Vec<String>>,
}

impl<'a> Scan<'a> {
    async fn new(query: &'a Query) -> laravel::Result<Self> {
        Ok(Self {
            query,
            languages: Languages::load().await?,
            fields: RecordType::query()
                .get()
                .await?
                .iter()
                .map(|record_type| (record_type.id, text_fields(record_type)))
                .collect(),
        })
    }

    fn scoped<T: Content>(&self, all: Builder<T>, ids: Option<&Vec<i64>>) -> Builder<T> {
        if self.query.pages.is_some() || self.query.records.is_some() {
            all.filter(T::key_column().is_in(ids.cloned().unwrap_or_default()))
        } else {
            all
        }
    }

    fn matching<T: Searchable>(&self, loaded: &Loaded<T>) -> Vec<(Place, usize)> {
        let fields = loaded
            .content
            .record_type_id()
            .and_then(|id| self.fields.get(&id))
            .map(Vec::as_slice)
            .unwrap_or_default();

        places(loaded, fields, &self.languages)
            .into_iter()
            .filter(|place| self.query.locale.as_ref().is_none_or(|locale| *locale == place.locale))
            .map(|place| {
                let count = count(&place.text, &self.query.find, self.query.ignore_case);

                (place, count)
            })
            .filter(|(_, count)| *count > 0)
            .collect()
    }

    async fn search<T: Searchable>(
        &self,
        all: Builder<T>,
        ids: Option<&Vec<i64>>,
        limit: usize,
        found: &mut SearchResults,
    ) -> laravel::Result<()> {
        let scope = self.scoped(all, ids);
        let mut batches = scope.chunk_by_id(BATCH);

        while let Some(rows) = batches.try_next().await? {
            for loaded in load(rows).await? {
                let mut hits = Vec::new();

                for (place, count) in self.matching(&loaded) {
                    found.matches += count;
                    found.places += 1;
                    if found.places <= limit {
                        hits.push(Hit {
                            excerpt: excerpt(&place.text, self.query),
                            key: place.key,
                            locale: place.locale,
                            count,
                        });
                    }
                }

                if !hits.is_empty() {
                    found.results.push(Found {
                        item: item(&loaded.content).await?,
                        hits,
                    });
                }
            }
        }

        Ok(())
    }

    async fn replace<T: Searchable>(
        &self,
        all: Builder<T>,
        ids: Option<&Vec<i64>>,
        replacement: &str,
        done: &mut Replacements,
    ) -> laravel::Result<()> {
        let scope = self.scoped(all, ids);
        let mut batches = scope.chunk_by_id(BATCH);

        while let Some(rows) = batches.try_next().await? {
            for mut loaded in load(rows).await? {
                let matching = self.matching(&loaded);
                if matching.is_empty() {
                    continue;
                }

                let count: usize = matching.iter().map(|(_, count)| count).sum();
                let changes = self.changes(&loaded, matching, replacement);
                if let Some(reason) = refusal(&loaded.content, &changes).await {
                    done.refused.push(Refused {
                        item: item(&loaded.content).await?,
                        reason,
                    });
                    continue;
                }

                content_saving::save(&mut loaded.content, changes).await?;
                done.replaced += count;
                done.changed.push(Replaced {
                    item: item(&loaded.content).await?,
                    replacements: count,
                    has_draft: loaded.content.draft_row().await?.is_some(),
                });
            }
        }

        Ok(())
    }

    fn changes<T: Searchable>(
        &self,
        loaded: &Loaded<T>,
        matching: Vec<(Place, usize)>,
        replacement: &str,
    ) -> ContentChanges {
        let mut changes = ContentChanges::default();
        let mut blocks: BTreeMap<i64, Value> = BTreeMap::new();
        let mut data = None;

        for (place, _) in matching {
            let text = replace_text(&place.text, &self.query.find, replacement, self.query.ignore_case);

            match place.spot {
                Spot::Text(attribute) => {
                    changes.texts.entry(attribute).or_default().insert(place.locale, text);
                }
                Spot::Block(id, path) => {
                    let content = blocks.entry(id).or_insert_with(|| {
                        loaded
                            .blocks
                            .iter()
                            .find(|block| block.id == id)
                            .and_then(|block| block.content.clone())
                            .unwrap_or_default()
                    });
                    put(content, &path, text);
                }
                Spot::Data(path) => {
                    let data = data.get_or_insert_with(|| loaded.content.revision_data().unwrap_or_default());
                    put(data, &path, text);
                }
            }
        }

        if !blocks.is_empty() {
            changes.blocks = Some(
                loaded
                    .blocks
                    .iter()
                    .map(|block| BlockInput {
                        id: Some(block.id),
                        r#type: block.r#type.clone(),
                        content: blocks
                            .remove(&block.id)
                            .or_else(|| block.content.clone())
                            .and_then(|content| content.as_object().cloned())
                            .unwrap_or_default(),
                    })
                    .collect(),
            );
        }
        changes.data = data.and_then(|data| data.as_object().cloned());

        changes
    }
}

fn put(node: &mut Value, pointer: &str, text: String) {
    *node.pointer_mut(pointer).unwrap_or(&mut Value::Null) = Value::String(text);
}

async fn refusal<T: Searchable>(content: &T, changes: &ContentChanges) -> Option<String> {
    let mut errors = InvalidInput::new();
    let public = content.computed_status().is_public();
    let published = content.published_locales();

    for (attribute, texts) in &changes.texts {
        for (locale, text) in texts {
            let field = format!("{attribute}.{locale}");
            if attribute == "title" {
                check_title(&mut errors, field, text.trim(), public && published.contains(locale)).await;
            } else {
                check_description(&mut errors, field, text).await;
            }
        }
    }

    errors
        .errors()
        .iter()
        .next()
        .map(|(field, messages)| format!("{field}: {}", messages.join(" ")))
}

pub async fn search(query: &Query, limit: usize) -> laravel::Result<SearchResults> {
    let scan = Scan::new(query).await?;
    let mut found = SearchResults::default();
    scan.search(Page::query(), query.pages.as_ref(), limit, &mut found)
        .await?;
    scan.search(Record::query(), query.records.as_ref(), limit, &mut found)
        .await?;

    Ok(found)
}

pub async fn replace(query: &Query, replacement: &str) -> laravel::Result<Replacements> {
    let scan = Scan::new(query).await?;
    let mut done = Replacements::default();
    scan.replace(Page::query(), query.pages.as_ref(), replacement, &mut done)
        .await?;
    scan.replace(Record::query(), query.records.as_ref(), replacement, &mut done)
        .await?;

    Ok(done)
}
