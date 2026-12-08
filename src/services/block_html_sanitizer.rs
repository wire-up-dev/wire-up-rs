use std::cell::Cell;

use lol_html::{RewriteStrSettings, element, rewrite_str};
use serde_json::{Map, Value};

const FORBIDDEN_ELEMENTS: [&str; 14] = [
    "script", "style", "iframe", "object", "embed", "form", "link", "meta", "base", "applet", "frame", "frameset",
    "noscript", "template",
];

const ANIMATION_ELEMENTS: [&str; 4] = ["animate", "set", "animatemotion", "animatetransform"];

fn verbatim_fields(block_type: &str) -> &'static [&'static str] {
    match block_type {
        "code" => &["code"],
        _ => &[],
    }
}

pub fn for_block(block_type: &str, content: Map<String, Value>) -> Map<String, Value> {
    let verbatim = verbatim_fields(block_type);

    content
        .into_iter()
        .map(|(key, value)| {
            let value = if verbatim.contains(&key.as_str()) {
                value
            } else {
                sanitized(value)
            };

            (key, value)
        })
        .collect()
}

pub fn content(content: Map<String, Value>) -> Map<String, Value> {
    content
        .into_iter()
        .map(|(key, value)| (key, sanitized(value)))
        .collect()
}

pub fn value(value: &str) -> String {
    if is_dangerous_url(value) {
        return String::new();
    }

    if !value.contains('<') {
        return value.to_owned();
    }

    without_dangerous_markup(value)
}

pub fn safe_url(value: &str) -> String {
    if is_dangerous_url(value) {
        String::new()
    } else {
        value.to_owned()
    }
}

fn sanitized(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(content(map)),
        Value::Array(items) => Value::Array(items.into_iter().map(sanitized).collect()),
        Value::String(text) => Value::String(self::value(&text)),
        other => other,
    }
}

fn is_dangerous_url(value: &str) -> bool {
    let normalized = value
        .trim_start_matches(|c: char| (c as u32) <= 0x20 || c == '\u{FEFF}' || (c.is_whitespace() && !c.is_control()))
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect::<String>()
        .to_lowercase();

    let scheme = ["javascript:", "vbscript:", "data:"]
        .iter()
        .any(|scheme| normalized.starts_with(scheme));

    scheme && !normalized.starts_with("data:image/")
}

fn without_dangerous_markup(value: &str) -> String {
    let removed = Cell::new(false);
    let settings = RewriteStrSettings::new().append_element_content_handler(element!("*", |element| {
        let name = element.tag_name();
        let animates_href = ANIMATION_ELEMENTS.contains(&name.as_str())
            && element
                .get_attribute("attributename")
                .is_some_and(|target| target.trim().to_lowercase().ends_with("href"));

        if FORBIDDEN_ELEMENTS.contains(&name.as_str()) || animates_href {
            element.remove();
            removed.set(true);

            return Ok(());
        }

        let dangerous = element
            .attributes()
            .iter()
            .filter(|attribute| is_script_attribute(&attribute.name()) || is_dangerous_url(&attribute.value()))
            .map(|attribute| attribute.name())
            .collect::<Vec<_>>();

        for attribute in dangerous {
            element.remove_attribute(&attribute);
            removed.set(true);
        }

        Ok(())
    }));

    let Ok(output) = rewrite_str(value, settings) else {
        return String::new();
    };

    if removed.get() { output } else { value.to_owned() }
}

fn is_script_attribute(name: &str) -> bool {
    name.starts_with("on")
        || name.starts_with("x-")
        || name.starts_with("wire:")
        || name.starts_with('@')
        || name.starts_with(':')
        || name == "shadowrootmode"
}
