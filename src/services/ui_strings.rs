use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Serialize;

use crate::services::date_names;

pub const AREAS: [(&str, &[&str]); 4] = [
    ("Account", &["site/account"]),
    ("Cart", &["site/cart"]),
    ("Sign in", &["auth"]),
    ("Site", &["site"]),
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CatalogGroup {
    pub group: String,
    pub strings: Vec<String>,
}

pub fn catalog() -> &'static [CatalogGroup] {
    static CATALOG: OnceLock<Vec<CatalogGroup>> = OnceLock::new();

    CATALOG.get_or_init(|| {
        let views = scan(&laravel::config().app.resource_path("views"));
        let emails = with_code_messages(views, EMAILS, &EMAIL_SOURCES);
        let mut catalog = with_code_messages(emails, FORM_MESSAGES, &FORM_MESSAGE_SOURCES);
        catalog.push(CatalogGroup {
            group: "Dates".to_owned(),
            strings: date_names::english().map(str::to_owned).collect(),
        });

        catalog
    })
}

pub const FORM_MESSAGES: &str = "Form messages";

const EMAILS: &str = "Emails";

const EMAIL_SOURCES: [&str; 6] = [
    include_str!("account_emails.rs"),
    include_str!("booking_messages.rs"),
    include_str!("invitations.rs"),
    include_str!("mail_frame.rs"),
    include_str!("order_messages.rs"),
    include_str!("submissions.rs"),
];

const FORM_MESSAGE_SOURCES: [&str; 14] = [
    include_str!("../http/handlers/account.rs"),
    include_str!("../http/handlers/auth.rs"),
    include_str!("../http/handlers/booking_site.rs"),
    include_str!("../http/handlers/forms.rs"),
    include_str!("../http/handlers/passkeys.rs"),
    include_str!("../http/handlers/shop_site.rs"),
    include_str!("../http/handlers/site.rs"),
    include_str!("../services/booking_actions.rs"),
    include_str!("../services/booking_block.rs"),
    include_str!("../services/field_errors.rs"),
    include_str!("../services/newsletter.rs"),
    include_str!("../services/orders.rs"),
    include_str!("../services/site_forms.rs"),
    include_str!("../services/subscriptions.rs"),
];

const TRANSLATING_CALLS: [&str; 7] = ["t", "t_with", "t_or_older", "phrase", "invalid", "refuse", "saved"];

pub fn with_code_messages(mut catalog: Vec<CatalogGroup>, group: &str, sources: &[&str]) -> Vec<CatalogGroup> {
    let seen: BTreeSet<&String> = catalog.iter().flat_map(|group| &group.strings).collect();
    let messages: BTreeSet<String> = sources
        .iter()
        .flat_map(|source| code_messages(source))
        .filter(|message| !seen.contains(message))
        .collect();

    if !messages.is_empty() {
        catalog.push(CatalogGroup {
            group: group.to_owned(),
            strings: messages.into_iter().collect(),
        });
    }

    catalog
}

pub fn code_messages(source: &str) -> Vec<String> {
    let constants = string_constants(source);
    let mut messages: Vec<String> = constants
        .iter()
        .map(|(_, value)| value)
        .filter(|value| value.starts_with(|character: char| character.is_uppercase()) && value.contains(' '))
        .cloned()
        .collect();

    for (name_start, _) in source.match_indices('(') {
        let name_begins = source[..name_start]
            .rfind(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
            .map_or(0, |index| index + 1);
        let name = &source[name_begins..name_start];
        let called_as_method = source[..name_begins].ends_with('.');
        let is_rule_message = called_as_method && name == "message";
        if !is_rule_message && (called_as_method || !TRANSLATING_CALLS.contains(&name)) {
            continue;
        }

        for argument in call_arguments(&source[name_start + 1..]) {
            let message = match argument {
                Argument::Literal(text) => text,
                Argument::Name(name) => match constants.iter().find(|(constant, _)| *constant == name) {
                    Some((_, value)) => value.clone(),
                    None => continue,
                },
            };
            if is_message(&message) {
                messages.push(message);
            }
        }
    }

    messages
}

fn is_message(text: &str) -> bool {
    text.starts_with(|character: char| character.is_uppercase()) || text.contains(' ')
}

fn string_constants(source: &str) -> Vec<(&str, String)> {
    source
        .lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let line = line.strip_prefix("pub ").unwrap_or(line).strip_prefix("const ")?;
            let (name, value) = line.split_once(": &str = \"")?;

            quoted(value, '"').map(|(value, _)| (name, value))
        })
        .collect()
}

enum Argument<'a> {
    Literal(String),
    Name(&'a str),
}

fn call_arguments(rest: &str) -> Vec<Argument<'_>> {
    let mut arguments = Vec::new();
    let mut depth = 0usize;
    let mut index = 0;

    while let Some(character) = rest[index..].chars().next() {
        match character {
            '"' => {
                let Some((text, consumed)) = quoted(&rest[index + 1..], '"') else {
                    break;
                };
                arguments.push(Argument::Literal(text));
                index += 1 + consumed;
                continue;
            }
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => break,
            ')' | ']' | '}' => depth -= 1,
            character if character.is_ascii_uppercase() => {
                let length = rest[index..]
                    .find(|next: char| !(next.is_ascii_uppercase() || next.is_ascii_digit() || next == '_'))
                    .unwrap_or(rest.len() - index);
                arguments.push(Argument::Name(&rest[index..index + length]));
                index += length;
                continue;
            }
            _ => {}
        }
        index += character.len_utf8();
    }

    arguments
}

pub fn strings() -> Vec<String> {
    catalog()
        .iter()
        .flat_map(|group| group.strings.iter().cloned())
        .collect()
}

pub fn scan(views: &Path) -> Vec<CatalogGroup> {
    let mut seen = BTreeSet::new();
    let mut catalog = Vec::new();

    for (group, paths) in AREAS {
        let mut strings = Vec::new();

        for path in paths {
            for file in template_files(&views.join(path)) {
                let Ok(contents) = std::fs::read_to_string(&file) else {
                    continue;
                };
                for string in extract(&contents) {
                    if !string.is_empty() && seen.insert(string.clone()) {
                        strings.push(string);
                    }
                }
            }
        }

        if !strings.is_empty() {
            strings.sort();
            catalog.push(CatalogGroup {
                group: group.to_owned(),
                strings,
            });
        }
    }

    catalog
}

fn template_files(path: &Path) -> Vec<PathBuf> {
    if path.is_file() {
        return vec![path.to_path_buf()];
    }
    let template = path.with_extension("html");
    if template.is_file() {
        return vec![template];
    }

    let Ok(entries) = std::fs::read_dir(path) else {
        return Vec::new();
    };

    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .flat_map(|entry| {
            if entry.is_dir() {
                template_files(&entry)
            } else if entry.extension().is_some_and(|extension| extension == "html") {
                vec![entry]
            } else {
                Vec::new()
            }
        })
        .collect();
    files.sort();

    files
}

pub fn extract(contents: &str) -> Vec<String> {
    let bytes = contents.as_bytes();
    let mut strings = Vec::new();
    let mut index = 0;

    while let Some(offset) = contents[index..].find("t(") {
        let start = index + offset;
        index = start + 2;

        let preceded_by_name = start > 0 && {
            let previous = bytes[start - 1];
            previous.is_ascii_alphanumeric() || previous == b'_' || previous == b'.'
        };
        if preceded_by_name {
            continue;
        }

        let rest = contents[index..].trim_start();
        let Some(quote) = rest.chars().next().filter(|quote| *quote == '\'' || *quote == '"') else {
            continue;
        };

        if let Some((string, consumed)) = quoted(&rest[1..], quote) {
            strings.push(string);
            index = contents.len() - rest.len() + 1 + consumed;
        }
    }

    strings
}

fn quoted(input: &str, quote: char) -> Option<(String, usize)> {
    let mut string = String::new();
    let mut characters = input.char_indices();

    while let Some((position, character)) = characters.next() {
        match character {
            '\\' => {
                let (_, escaped) = characters.next()?;
                string.push(match escaped {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    other => other,
                });
            }
            character if character == quote => return Some((string, position + 1)),
            character => string.push(character),
        }
    }

    None
}
