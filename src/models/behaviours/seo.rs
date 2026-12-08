use laravel::db::Builder;
use laravel::str::Str;
use serde_json::Value;

use crate::localization;
use crate::models::behaviours::{HasBlocks, truthy};

pub fn excerpt(text: &str, chars: usize) -> String {
    text.limit_with(chars, "").trim().to_owned()
}

pub fn strip_tags(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut inside_tag = false;

    for character in html.chars() {
        match character {
            '<' => inside_tag = true,
            '>' if inside_tag => inside_tag = false,
            _ if !inside_tag => text.push(character),
            _ => {}
        }
    }

    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
}

const PROSE_FIELDS: [&str; 16] = [
    "heading",
    "subheading",
    "intro",
    "lead",
    "body",
    "quote",
    "question",
    "answer",
    "title",
    "description",
    "caption",
    "label",
    "value",
    "role",
    "bio",
    "address",
];

pub fn html_to_text(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut inside_tag = false;

    for character in crate::blocks::block_breaks_to_spaces(html).chars() {
        match character {
            '<' => inside_tag = true,
            '>' if inside_tag => inside_tag = false,
            _ if !inside_tag => text.push(character),
            _ => {}
        }
    }

    crate::services::html_markdown::decode_entities(&text)
        .replace('\u{00A0}', " ")
        .squish()
}

fn harvest_text(node: &Value, locale: &str, default: &str, parts: &mut Vec<String>) {
    let entries: Vec<(String, &Value)> = match node {
        Value::Object(map) => map.iter().map(|(key, value)| (key.clone(), value)).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, value)| (index.to_string(), value))
            .collect(),
        _ => return,
    };
    let rank = |key: &str| {
        PROSE_FIELDS
            .iter()
            .position(|field| *field == key)
            .unwrap_or(PROSE_FIELDS.len())
    };
    let mut entries = entries;
    entries.sort_by_key(|(key, _)| rank(key));

    for (key, value) in entries {
        if !value.is_object() && !value.is_array() {
            continue;
        }

        let text = value.get(locale).or_else(|| value.get(default));

        if PROSE_FIELDS.contains(&key.as_str())
            && let Some(Value::String(text)) = text
        {
            parts.push(text.clone());
            continue;
        }

        harvest_text(value, locale, default, parts);
    }
}

pub fn block_plain_text(content: &Value, locale: &str) -> String {
    let mut parts = Vec::new();
    harvest_text(content, locale, &localization::default_locale(), &mut parts);

    html_to_text(&parts.join(" "))
}

pub trait HasSeo: HasBlocks {
    fn is_noindex(&self) -> bool {
        self.metadata()
            .and_then(|metadata| metadata.get("noindex"))
            .is_some_and(truthy)
    }

    fn is_members_only(&self) -> bool {
        self.metadata()
            .and_then(|metadata| metadata.get("members_only"))
            .is_some_and(truthy)
    }

    fn lead_text(&self, _locale: &str) -> String {
        String::new()
    }

    fn plain_text(&self, locale: Option<&str>) -> impl Future<Output = laravel::Result<String>> + Send {
        async move {
            let locale = locale.map_or_else(localization::current_locale, str::to_owned);
            let mut parts = vec![self.lead_text(&locale)];

            for block in self.block_rows().await? {
                if let Some(content) = &block.content {
                    parts.push(block_plain_text(content, &locale));
                }
            }

            Ok(parts
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
                .squish())
        }
    }

    fn text_excerpt(&self, chars: usize, locale: Option<&str>) -> impl Future<Output = laravel::Result<String>> + Send {
        async move { Ok(excerpt(&self.plain_text(locale).await?, chars)) }
    }

    fn visible_to_visitor(query: Builder<Self>, is_guest: bool) -> Builder<Self> {
        if !is_guest {
            return query;
        }

        let members_only = || Self::metadata_column().path("members_only");

        query.filter(members_only().is_null() | members_only().eq(false))
    }
}
