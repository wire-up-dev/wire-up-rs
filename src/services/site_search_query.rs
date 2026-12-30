use std::cmp::Reverse;
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::LazyLock;

use laravel::db::{Builder, Condition};
use laravel::str::Str;
use laravel::stream::TryStreamExt;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::Value;

use crate::localization;
use crate::models::behaviours::{Content, block_plain_text, html_to_text, pick_translation};
use crate::models::{
    Block, FieldType, HasPublishing, HasSeo, HasSlugs, HasTranslations, Page, Record, RecordType, Translation,
    field_key, field_type,
};
use crate::services::media_urls::media_image_url;
use crate::services::search_words::every_word;

const BATCH: u64 = 200;
const MAX_WORDS: usize = 8;
const EXCERPT_LENGTH: usize = 160;
const EXCERPT_LEAD: usize = 60;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ExcerptPart {
    pub text: String,
    pub matched: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct SearchResult {
    pub title: String,
    pub excerpt: String,
    pub parts: Vec<ExcerptPart>,
    pub url: String,
    pub image: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SearchGroup {
    pub key: String,
    pub default_label: String,
    pub total: u64,
    pub page: u64,
    pub results: Vec<SearchResult>,
}

struct Document {
    id: i64,
    published_at: Option<Timestamp>,
    title: String,
    summary: Vec<String>,
    body: String,
}

static LATIN: LazyLock<Vec<String>> = LazyLock::new(|| without_accents('\u{00C0}'..='\u{024F}'));
static LATIN_ADDITIONAL: LazyLock<Vec<String>> = LazyLock::new(|| without_accents('\u{1E00}'..='\u{1EFF}'));

type Score = (usize, usize, usize);

pub async fn search(
    query: &str,
    sources: &[String],
    per_type: i64,
    is_guest: bool,
) -> laravel::Result<Vec<SearchGroup>> {
    let words = search_words(query);
    let per_type = per_type.clamp(1, 24).unsigned_abs();
    let mut groups = Vec::new();

    if !words.is_empty() {
        for source in sources {
            groups.extend(source_group(source, &words, 1, per_type, is_guest).await?);
        }
    }

    Ok(groups)
}

pub async fn search_source(
    query: &str,
    source: &str,
    page: u64,
    per_page: u64,
    is_guest: bool,
) -> laravel::Result<Option<SearchGroup>> {
    let words = search_words(query);
    if words.is_empty() {
        return Ok(None);
    }

    source_group(source, &words, page, per_page.max(1), is_guest).await
}

async fn source_group(
    source: &str,
    words: &[String],
    page: u64,
    per_page: u64,
    is_guest: bool,
) -> laravel::Result<Option<SearchGroup>> {
    let source = source.trim();

    if source == "pages" {
        pages_group(words, page, per_page, is_guest).await
    } else {
        match record_type(source).await? {
            Some(record_type) => record_group(source, &record_type, words, page, per_page, is_guest).await,
            None => Ok(None),
        }
    }
}

async fn record_type(source: &str) -> laravel::Result<Option<RecordType>> {
    let condition = match source.parse::<f64>() {
        Ok(id) => RecordType::id.eq(id as i64),
        Err(_) => RecordType::key.eq(source),
    };

    RecordType::query().filter(condition).first().await
}

pub fn matching_search(search: &str, record_type: &RecordType) -> Condition {
    let locale = localization::current_locale();
    let mut paths = vec![format!("heading->{locale}")];
    paths.extend(record_type.searchable_fields().into_iter().map(|(key, translatable)| {
        if translatable { format!("{key}->{locale}") } else { key }
    }));

    every_word(search, |word| {
        paths
            .iter()
            .fold(Record::translation_like("title", word), |found, path| {
                found | Record::data.path(path.clone()).like(format!("%{word}%"))
            })
    })
}

async fn record_group(
    source: &str,
    record_type: &RecordType,
    words: &[String],
    page: u64,
    per_page: u64,
    is_guest: bool,
) -> laravel::Result<Option<SearchGroup>> {
    if !record_type.has_detail_page {
        return Ok(None);
    }

    let live = Record::visible_to_visitor(
        Record::query().filter(Record::record_type_id.eq(record_type.id) & Record::published_in_locale(None).await?),
        is_guest,
    );
    let fields = searched_fields(record_type);
    let ranked = ranked_ids(&live, words, |record: &Record, locale| {
        record_texts(record, &fields, locale)
    })
    .await?;
    let total = ranked.len() as u64;
    let Some((page, ids)) = page_of(&ranked, page, per_page) else {
        return Ok(None);
    };

    let records = in_order(Record::query().filter(Record::id.is_in(ids.clone())).get().await?, &ids);
    let locale = localization::current_locale();
    let documents = documents(&records, &locale, &|record: &Record, locale| {
        record_texts(record, &fields, locale)
    })
    .await?;
    let mut results = Vec::new();
    for (record, document) in records.iter().zip(&documents) {
        let excerpt = matching_excerpt(document, &record.display_excerpt(EXCERPT_LENGTH).await?, words);

        results.push(SearchResult {
            title: record.display_heading().await?,
            parts: marked(&excerpt, words),
            excerpt,
            url: record.url(record_type).await?,
            image: record
                .primary_image(record_type)
                .await?
                .map(|item| media_image_url(&item, 800)),
        });
    }

    Ok(Some(SearchGroup {
        key: source.to_owned(),
        default_label: record_type.display_name().await?,
        total,
        page,
        results,
    }))
}

async fn pages_group(
    words: &[String],
    page: u64,
    per_page: u64,
    is_guest: bool,
) -> laravel::Result<Option<SearchGroup>> {
    let live = Page::visible_to_visitor(Page::query().filter(Page::published_in_locale(None).await?), is_guest);
    let no_extra = |_: &Page, _: &str| (None, Vec::new());
    let ranked = ranked_ids(&live, words, no_extra).await?;
    let total = ranked.len() as u64;
    let Some((page, ids)) = page_of(&ranked, page, per_page) else {
        return Ok(None);
    };

    let pages = in_order(Page::query().filter(Page::id.is_in(ids.clone())).get().await?, &ids);
    let documents = documents(&pages, &localization::current_locale(), &no_extra).await?;
    let mut results = Vec::new();
    for (page, document) in pages.iter().zip(&documents) {
        let lead = document.summary.first().unwrap_or(&document.body);
        let excerpt = matching_excerpt(document, &lead.limit(EXCERPT_LENGTH), words);
        let slug = page.slug().await?;

        results.push(SearchResult {
            title: page.translation("title").await?,
            parts: marked(&excerpt, words),
            excerpt,
            url: localization::url(&format!("/{slug}")).await,
            image: None,
        });
    }

    Ok(Some(SearchGroup {
        key: "pages".to_owned(),
        default_label: localization::t("Pages").await,
        total,
        page,
        results,
    }))
}

fn page_of(ranked: &[i64], page: u64, per_page: u64) -> Option<(u64, Vec<i64>)> {
    let last = (ranked.len() as u64).div_ceil(per_page);
    if last == 0 {
        return None;
    }

    let page = page.clamp(1, last);
    let skip = usize::try_from((page - 1) * per_page).unwrap_or(usize::MAX);
    let take = usize::try_from(per_page).unwrap_or(usize::MAX);

    Some((page, ranked.iter().skip(skip).take(take).copied().collect()))
}

fn in_order<T: Content>(mut rows: Vec<T>, ids: &[i64]) -> Vec<T> {
    rows.sort_by_key(|row| ids.iter().position(|id| *id == row.key()));

    rows
}

async fn ranked_ids<T: HasSeo>(
    live: &Builder<T>,
    words: &[String],
    texts: impl Fn(&T, &str) -> (Option<String>, Vec<String>) + Send + Sync,
) -> laravel::Result<Vec<i64>> {
    let locale = localization::current_locale();
    let mut found: Vec<(Score, Option<Timestamp>, i64)> = Vec::new();
    let mut batches = live.chunk_by_id(BATCH);

    while let Some(rows) = batches.try_next().await? {
        for document in documents(&rows, &locale, &texts).await? {
            if let Some(score) = score(&document, words) {
                found.push((score, document.published_at, document.id));
            }
        }
    }
    found.sort_unstable_by_key(|entry| Reverse(*entry));

    Ok(found.into_iter().map(|(_, _, id)| id).collect())
}

async fn documents<T: HasSeo>(
    rows: &[T],
    locale: &str,
    texts: &(impl Fn(&T, &str) -> (Option<String>, Vec<String>) + Sync),
) -> laravel::Result<Vec<Document>> {
    let ids: Vec<i64> = rows.iter().map(Content::key).collect();
    let mut translations: HashMap<i64, Vec<Translation>> = HashMap::new();
    for row in Translation::query()
        .filter(
            Translation::translatable_type.eq(T::translatable())
                & Translation::translatable_id.is_in(ids.clone())
                & Translation::key.is_in(["title", "description"]),
        )
        .order_by(Translation::id)
        .get()
        .await?
    {
        translations.entry(row.translatable_id).or_default().push(row);
    }
    let mut bodies: HashMap<i64, Vec<String>> = HashMap::new();
    for block in Block::query()
        .filter(Block::blockable_type.eq(T::blockable()) & Block::blockable_id.is_in(ids))
        .order_by(Block::position)
        .order_by(Block::id)
        .get()
        .await?
    {
        if let Some(content) = &block.content {
            bodies
                .entry(block.blockable_id)
                .or_default()
                .push(block_plain_text(content, locale));
        }
    }

    Ok(rows
        .iter()
        .map(|row| {
            let translated = |key: &str| {
                translations
                    .get(&row.key())
                    .and_then(|rows| pick_translation(rows, key, locale))
                    .and_then(|row| row.body.as_deref())
                    .map(html_to_text)
                    .filter(|text| !text.is_empty())
            };
            let (heading, extra) = texts(row, locale);

            Document {
                id: row.key(),
                published_at: row.published_at(),
                title: heading
                    .into_iter()
                    .chain(translated("title"))
                    .collect::<Vec<_>>()
                    .join(" "),
                summary: extra.into_iter().chain(translated("description")).collect(),
                body: bodies.remove(&row.key()).unwrap_or_default().join(" "),
            }
        })
        .collect())
}

fn searched_fields(record_type: &RecordType) -> Vec<(String, bool)> {
    let linked: Vec<String> = record_type
        .field_list()
        .iter()
        .filter(|field| field_type(field) == Some(FieldType::Relationship))
        .map(field_key)
        .collect();

    std::iter::once(("overview".to_owned(), true))
        .chain(record_type.searchable_fields())
        .filter(|(key, _)| !linked.contains(key))
        .collect()
}

fn record_texts(record: &Record, fields: &[(String, bool)], locale: &str) -> (Option<String>, Vec<String>) {
    let text = |key: &str, translatable: bool| {
        let value = record.data.as_ref()?.get(key)?;
        let mut parts = Vec::new();
        collect_text(
            if translatable {
                localization::text_or_default(value, locale)?
            } else {
                value
            },
            &mut parts,
        );

        Some(html_to_text(&parts.join(", "))).filter(|text| !text.is_empty())
    };

    (
        text("heading", true),
        fields
            .iter()
            .filter_map(|(key, translatable)| text(key, *translatable))
            .collect(),
    )
}

fn collect_text(value: &Value, parts: &mut Vec<String>) {
    match value {
        Value::String(text) => parts.push(text.clone()),
        Value::Number(number) => parts.push(number.to_string()),
        Value::Array(items) => items.iter().for_each(|item| collect_text(item, parts)),
        _ => {}
    }
}

fn search_words(query: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();

    for word in fold(query).split_whitespace() {
        let word = word.trim_matches(|character: char| "\"',.;:!?()[]“”«»„".contains(character));
        if !word.is_empty() && !words.iter().any(|known| known == word) {
            words.push(word.to_owned());
        }
    }
    words.truncate(MAX_WORDS);

    words
}

fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }

    let mut folded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(|character: char| !character.is_ascii()) {
        folded.push_str(&rest[..start]);
        let mut characters = rest[start..].chars();
        if let Some(character) = characters.next() {
            fold_character(character, &mut folded);
        }
        rest = characters.as_str();
    }
    folded.push_str(rest);
    folded.make_ascii_lowercase();

    folded
}

fn without_accents(characters: RangeInclusive<char>) -> Vec<String> {
    characters
        .map(|character| {
            if character.is_alphabetic() {
                character.to_string().ascii().to_lowercase()
            } else {
                character.to_string()
            }
        })
        .collect()
}

fn fold_character(character: char, folded: &mut String) {
    match character {
        '\u{0300}'..='\u{036F}' => {}
        '‘' | '’' => folded.push('\''),
        '\u{00C0}'..='\u{024F}' => folded.push_str(&LATIN[character as usize - 0xC0]),
        '\u{1E00}'..='\u{1EFF}' => folded.push_str(&LATIN_ADDITIONAL[character as usize - 0x1E00]),
        _ if character.is_ascii() => folded.push(character.to_ascii_lowercase()),
        _ => folded.extend(character.to_lowercase()),
    }
}

fn score(document: &Document, words: &[String]) -> Option<Score> {
    let title = fold(&document.title);
    let summary = fold(&document.summary.join(" "));
    let mut body = None;
    let mut score = (0, 0, 0);

    for word in words {
        let in_title = title.contains(word.as_str());
        let in_summary = summary.contains(word.as_str());
        if !in_title && !in_summary && !body.get_or_insert_with(|| fold(&document.body)).contains(word.as_str()) {
            return None;
        }

        score.0 += usize::from(in_title);
        score.1 += usize::from(in_title && starts_a_word(&title, word));
        score.2 += usize::from(in_summary);
    }

    Some(score)
}

fn starts_a_word(text: &str, word: &str) -> bool {
    text.match_indices(word)
        .any(|(start, _)| !text[..start].chars().next_back().is_some_and(char::is_alphanumeric))
}

fn matching_excerpt(document: &Document, lead: &str, words: &[String]) -> String {
    let title = fold(&document.title);
    let shown = fold(lead);
    let missing: Vec<String> = words
        .iter()
        .filter(|word| !title.contains(word.as_str()) && !shown.contains(word.as_str()))
        .cloned()
        .collect();
    if missing.is_empty() {
        return lead.to_owned();
    }

    let found = |text: &str| {
        let text = fold(text);

        missing.iter().filter(|word| text.contains(word.as_str())).count()
    };
    let mut best = (0, lead);
    for text in document.summary.iter().chain([&document.body]) {
        let count = found(text);
        if count > best.0 {
            best = (count, text);
        }
    }

    match matches(best.1, &missing).first() {
        Some((start, end)) => snippet(best.1, *start, *end),
        None => lead.to_owned(),
    }
}

fn snippet(text: &str, start: usize, end: usize) -> String {
    let characters: Vec<char> = text.chars().collect();
    let length = characters.len();
    let mut from = if length <= EXCERPT_LENGTH {
        0
    } else {
        start.saturating_sub(EXCERPT_LEAD).min(length - EXCERPT_LENGTH)
    };
    let sentence = (from.max(2)..=start)
        .rev()
        .find(|index| characters[index - 1].is_whitespace() && matches!(characters[index - 2], '.' | '!' | '?' | '…'));
    if let Some(sentence) = sentence {
        from = sentence;
    } else if from > 0
        && let Some(space) = characters[from..start]
            .iter()
            .position(|character| character.is_whitespace())
    {
        from += space + 1;
    }
    let mut to = (from + EXCERPT_LENGTH).max(end).min(length);
    if to < length
        && let Some(space) = characters[end..to]
            .iter()
            .rposition(|character| character.is_whitespace())
    {
        to = end + space;
    }
    let shown: String = characters[from..to].iter().collect();

    format!(
        "{}{}{}",
        if from > 0 && sentence.is_none() { "..." } else { "" },
        shown.trim(),
        if to < length { "..." } else { "" }
    )
}

fn matches(text: &str, words: &[String]) -> Vec<(usize, usize)> {
    let mut folded = String::with_capacity(text.len());
    let mut origins = Vec::with_capacity(text.len());
    for (index, character) in text.chars().enumerate() {
        fold_character(character, &mut folded);
        origins.resize(folded.len(), index);
    }

    let mut found: Vec<(usize, usize)> = words
        .iter()
        .flat_map(|word| folded.match_indices(word.as_str()))
        .map(|(start, word)| (origins[start], origins[start + word.len() - 1] + 1))
        .collect();
    found.sort_unstable();
    found.dedup_by(|next, kept| {
        let joined = next.0 <= kept.1;
        if joined {
            kept.1 = kept.1.max(next.1);
        }

        joined
    });

    found
}

fn marked(text: &str, words: &[String]) -> Vec<ExcerptPart> {
    let characters: Vec<char> = text.chars().collect();
    let mut parts = Vec::new();
    let mut add = |from: usize, to: usize, matched: bool| {
        if from < to {
            parts.push(ExcerptPart {
                text: characters[from..to].iter().collect(),
                matched,
            });
        }
    };
    let mut position = 0;
    for (start, end) in matches(text, words) {
        add(position, start, false);
        add(start, end, true);
        position = end;
    }
    add(position, characters.len(), false);

    parts
}

pub fn sources_from(content: &Value) -> Vec<String> {
    let items: Vec<&Value> = match content.get("sources") {
        Some(Value::Array(items)) => items.iter().collect(),
        Some(Value::Object(items)) => items.values().collect(),
        Some(Value::Null) | None => Vec::new(),
        Some(value) => vec![value],
    };

    items
        .into_iter()
        .filter_map(|item| match item {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            Value::Bool(true) => Some("1".to_owned()),
            Value::Bool(false) => Some(String::new()),
            _ => None,
        })
        .collect()
}
