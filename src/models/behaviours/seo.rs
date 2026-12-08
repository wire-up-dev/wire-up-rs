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

fn collect_text(value: &Value, locale: &str, text: &mut Vec<String>) {
    match value {
        Value::String(string) => {
            let stripped = strip_tags(string);

            if !stripped.trim().is_empty() {
                text.push(stripped);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect_text(item, locale, text)),
        Value::Object(map) => match map.get(locale) {
            Some(localized) if map.keys().all(|key| key.len() <= 6 && !key.contains(' ')) => {
                collect_text(localized, locale, text);
            }
            _ => map.values().for_each(|item| collect_text(item, locale, text)),
        },
        _ => {}
    }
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

    fn plain_text(&self, locale: Option<&str>) -> impl Future<Output = laravel::Result<String>> + Send {
        async move {
            let locale = locale.map_or_else(localization::current_locale, str::to_owned);
            let mut text = Vec::new();

            for block in self.block_rows().await? {
                if let Some(content) = &block.content {
                    collect_text(content, &locale, &mut text);
                }
            }

            Ok(text.join(" ").squish())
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
